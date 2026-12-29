package runner

// Credential hygiene for source URLs (Lane 11 item 1,
// 2026-12-08). A production caller makes a private repo
// fetchable by embedding a token in the source URL
// (https://x-access-token:<token>@github.com/owner/repo.git).
// That URL is an input to the machinery, never a fact the
// pack may record: the pack is rendered into panel material
// sent to the judge provider, logged on the diag channel, and
// kept as evidence, so the credential must be stripped from
// every string the runner records or logs. The clone also
// persists the URL git was given into the scratch clone's
// .git/config, so the clone step rewrites the stored remote
// to the credential-free form as soon as the clone exists.
//
// The rule here is mechanical, not best effort: any string
// derived from the source URL that reaches a StepResult, the
// pack's Repo label, or a diag field passes through scrubURL
// with the source's secret set, and the secret set covers the
// full credentialed URL, the bare password, and the bare
// userinfo, so a partial echo (git quoting only the authority,
// say) still cannot carry the token out.

import (
	"net/url"
	"strings"
)

// urlSecrets splits a source URL into its display form (the
// URL with any userinfo removed) and the secret strings that
// must never be recorded: the URL as given, the userinfo, and
// the password alone. A URL without userinfo has no secrets
// and displays as itself. An unparseable value displays as
// itself with no secrets; source URLs are built by callers in
// this codebase, and the parse failure shape is a plain host
// path, never a credential.
func urlSecrets(raw string) (display string, secrets []string) {
	u, err := url.Parse(raw)
	if err != nil || u.User == nil {
		return raw, nil
	}
	displayURL := *u
	displayURL.User = nil
	display = displayURL.String()
	secrets = append(secrets, raw)
	if ui := u.User.String(); ui != "" {
		secrets = append(secrets, ui)
	}
	if pw, ok := u.User.Password(); ok && pw != "" {
		secrets = append(secrets, pw)
	}
	return display, secrets
}

// scrubURL replaces every occurrence of each secret in s with
// the display form when the secret is the full URL and with a
// fixed marker otherwise, so a recorded string keeps its shape
// (a reader can still tell a URL was there) without carrying
// the credential. Longest secrets are replaced first, so the
// full URL wins over its own substrings.
func scrubURL(s string, display string, secrets []string) string {
	if s == "" || len(secrets) == 0 {
		return s
	}
	ordered := append([]string(nil), secrets...)
	for i := 0; i < len(ordered); i++ {
		for j := i + 1; j < len(ordered); j++ {
			if len(ordered[j]) > len(ordered[i]) {
				ordered[i], ordered[j] = ordered[j], ordered[i]
			}
		}
	}
	for _, secret := range ordered {
		if secret == "" {
			continue
		}
		replacement := "***"
		if secret == display {
			continue
		}
		if strings.Contains(secret, "://") {
			replacement = display
		}
		s = strings.ReplaceAll(s, secret, replacement)
	}
	return s
}

// scrubStep removes the source URL's secrets from every
// recorded field of one step: the command line (the resolve
// and clone steps carry the URL in argv), the plain error,
// and the captured output head and tail (a child echoing its
// arguments, or a git build that does not strip userinfo,
// would otherwise put the token in the evidence).
func scrubStep(res StepResult, display string, secrets []string) StepResult {
	if len(secrets) == 0 {
		return res
	}
	res.Command = scrubURL(res.Command, display, secrets)
	res.Err = scrubURL(res.Err, display, secrets)
	res.OutputTail = scrubURL(res.OutputTail, display, secrets)
	res.OutputHead = scrubURL(res.OutputHead, display, secrets)
	return res
}

// scrubPack applies scrubStep to every step of a pack and
// restates the pack's Repo label in display form. Run calls
// it on every pack before the pack leaves the runner, so no
// return path (success, a failed step, a finished verdict)
// can carry the credential.
func scrubPack(pack EvidencePack, display string, secrets []string) EvidencePack {
	if len(secrets) == 0 {
		return pack
	}
	pack.Repo = display
	for i, step := range pack.Steps {
		pack.Steps[i] = scrubStep(step, display, secrets)
	}
	return pack
}
