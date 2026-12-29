package config

// Derived values: list views, configured checks, and
// duration and profile helpers computed from the raw fields.

import (
	"fmt"
	"strings"
	"time"
)

// RiskNeverLightList parses RiskNeverLightSurfaces as a trimmed slice.
func (c Config) RiskNeverLightList() []string { return splitCSV(c.RiskNeverLightSurfaces) }

// RiskCohortRepoList parses RiskCohortRepos as a trimmed slice.
func (c Config) RiskCohortRepoList() []string { return splitCSV(c.RiskCohortRepos) }

// RiskCohortAuthorList parses RiskCohortAuthors as a trimmed slice.
func (c Config) RiskCohortAuthorList() []string { return splitCSV(c.RiskCohortAuthors) }

func splitCSV(raw string) []string {
	var out []string
	for _, part := range strings.Split(raw, ",") {
		if s := strings.TrimSpace(part); s != "" {
			out = append(out, s)
		}
	}
	return out
}

// AFDBConfigured reports whether the AlphaFlux grant source is
// fully configured: URL, user and pass all set. Validation has
// already refused any partial set by the time callers ask.
func (c Config) AFDBConfigured() bool {
	return c.AFDBURL != "" && c.AFDBUser != "" && c.AFDBPass != ""
}

// GHAppConfigured reports whether the GitHub App identity is
// fully configured: id and key both set. Validation has already
// refused any partial set by the time callers ask.
func (c Config) GHAppConfigured() bool {
	return c.GHAppID != "" && c.GHAppKeyB64 != ""
}

// ResultsGHAppConfigured reports whether the results (write)
// GitHub App identity is fully configured.
func (c Config) ResultsGHAppConfigured() bool {
	return c.ResultsGHAppID != "" && c.ResultsGHAppKeyB64 != ""
}

// AFDBCacheTTL is the grant lookup cache lifetime as a duration.
func (c Config) AFDBCacheTTL() time.Duration {
	return time.Duration(c.AFDBCacheTTLSec) * time.Second
}

// RequestTimeout is the per-request timeout as a duration.
func (c Config) RequestTimeout() time.Duration {
	return time.Duration(c.RequestTimeoutSec) * time.Second
}

// PanelTimeout is the budget for one whole panel execution
// (all sections of a chunked run) as a duration. Panel call
// sites use it instead of RequestTimeout so a long sectioned
// run is not killed by the per-request budget.
func (c Config) PanelTimeout() time.Duration {
	return time.Duration(c.PanelTimeoutSec) * time.Second
}

// TelemetryInterval is the OpenTelemetry metrics export
// period as a duration (Lane 6 item 2).
func (c Config) TelemetryInterval() time.Duration {
	return time.Duration(c.TelemetryIntervalSec) * time.Second
}

// IdempotencyWindow is the run-creation replay window as a
// duration (Lane 7 item 36).
func (c Config) IdempotencyWindow() time.Duration {
	return time.Duration(c.IdempotencyWindowSec) * time.Second
}

// AuditPackFitTimeout is the bound on one judge_fit.py run
// (a fit or a drift check) as a duration (Lane A, pack-fed
// program, 2026-12-09).
func (c Config) AuditPackFitTimeout() time.Duration {
	return time.Duration(c.AuditPackFitTimeoutSec) * time.Second
}

// AuditPackCalibTimeout is the bound on one verify_pack.py
// --calibrate run as a duration (Lane C, pack-fed program,
// 2026-12-09).
func (c Config) AuditPackCalibTimeout() time.Duration {
	return time.Duration(c.AuditPackCalibTimeoutSec) * time.Second
}

// AuditPackScriptsConfigured reports whether the audit pack
// tools are configured on this server (pack-fed program
// Lane B): the scripts directory is named. Whether the
// scripts actually exist there is the packbuild module's own
// check at build time; an empty directory name is the
// unconfigured state the pack doors answer plainly.
func (c Config) AuditPackScriptsConfigured() bool {
	return strings.TrimSpace(c.AuditPackScriptsDir) != ""
}

// PackCheckTimeout is the per static check cap for the pack
// build truth as a duration (pack-fed program Lane B).
func (c Config) PackCheckTimeout() time.Duration {
	return time.Duration(c.PackCheckTimeoutSec) * time.Second
}

// PackToolTimeout is the per tool run cap (Repomix,
// slice_pack, verify_pack) as a duration (pack-fed program
// Lane B).
func (c Config) PackToolTimeout() time.Duration {
	return time.Duration(c.PackToolTimeoutSec) * time.Second
}

// PublicProfile reports whether this deployment is a
// public one: the explicit flag is set, or the configured
// domain is the production domain. Safety refusals that
// name the public profile (code logging above all) read
// this, so the definition lives in exactly one place.
func (c Config) PublicProfile() bool {
	return c.PublicDeployment || c.Domain == PublicDomain
}

// ProviderDialTimeout is the guarded provider dial's bound
// as a duration.
func (c Config) ProviderDialTimeout() time.Duration {
	return time.Duration(c.ProviderDialTimeoutSec) * time.Second
}

// PanelCallTimeout is the budget for ONE judge call, as a
// duration: the HTTP client timeout behind a single critic,
// verify, or cross-check request. It is deliberately much
// smaller than the whole-run budget (PanelTimeout), so a
// hung call dies on its own clock and the run keeps the
// rest of its budget for the remaining calls and units.
func (c Config) PanelCallTimeout() time.Duration {
	return time.Duration(c.PanelCallTimeoutSec) * time.Second
}

// PanelUnitTimeout is the budget for ONE (section, pass)
// unit of a chunked panel run, as a duration: all the
// critic calls for that unit together, bounded again by
// the whole-run context above it.
func (c Config) PanelUnitTimeout() time.Duration {
	return time.Duration(c.PanelUnitTimeoutSec) * time.Second
}

// RetryProbeTimeout is the bound for ONE judge health
// probe call before a retry, as a duration. A hand built
// config with no positive value falls back to the
// default 10 seconds, never to an unbounded probe.
func (c Config) RetryProbeTimeout() time.Duration {
	if c.RetryProbeTimeoutSec <= 0 {
		return 10 * time.Second
	}
	return time.Duration(c.RetryProbeTimeoutSec) * time.Second
}

// RetryBackoffBase is the first wait between two probes
// of a down judge, as a duration. A hand built config
// with no positive value falls back to the default 15
// seconds.
func (c Config) RetryBackoffBase() time.Duration {
	if c.RetryBackoffBaseSec <= 0 {
		return 15 * time.Second
	}
	return time.Duration(c.RetryBackoffBaseSec) * time.Second
}

// RetryBackoffCap is the longest single wait between two
// probes of a down judge, as a duration: the doubling
// backoff never sleeps longer than this at a step. A
// hand built config with no positive value falls back
// to the default 60 seconds, and the cap never reads
// below the base.
func (c Config) RetryBackoffCap() time.Duration {
	cap := 60 * time.Second
	if c.RetryBackoffCapSec > 0 {
		cap = time.Duration(c.RetryBackoffCapSec) * time.Second
	}
	if base := c.RetryBackoffBase(); cap < base {
		return base
	}
	return cap
}

// RetryProbeWaitMax is the total wait budget one retry
// spends probing a down judge before it launches anyway,
// as a duration. A hand built config with no positive
// value falls back to the default 180 seconds; turning
// the wait off entirely is RetryProbeEnabled's job, so
// a zero here never silently disables the probe's
// patience.
func (c Config) RetryProbeWaitMax() time.Duration {
	if c.RetryProbeWaitMaxSec <= 0 {
		return 180 * time.Second
	}
	return time.Duration(c.RetryProbeWaitMaxSec) * time.Second
}

// LocalJudgePrefillFloor is the prompt processing rate
// the local judge speed guard credits a call with when
// the server reported no timings of its own, in tokens
// per second. A hand built config with no positive value
// falls back to the default 250, never to a zero floor
// that would credit the call no prompt time at all.
func (c Config) LocalJudgePrefillFloor() float64 {
	if c.LocalJudgePrefillFloorTokPerSec <= 0 {
		return 250
	}
	return c.LocalJudgePrefillFloorTokPerSec
}

// WalkTimeout is the budget for one live walk (the whole walker
// request, all three screenshots) as a duration.
func (c Config) WalkTimeout() time.Duration {
	return time.Duration(c.WalkTimeoutSec) * time.Second
}

// SessionTTL is the session lifetime as a duration.
func (c Config) SessionTTL() time.Duration {
	return time.Duration(c.SessionTTLHours) * time.Hour
}

// SignInCodeTTL is the email sign-in code lifetime as a
// duration.
func (c Config) SignInCodeTTL() time.Duration {
	return time.Duration(c.SignInCodeTTLSec) * time.Second
}

// String renders the configuration for logs and debug output.
// The API key is never included, in whole or in part.
func (c Config) String() string {
	keyState := "unset"
	if c.MiMoAPIKey != "" {
		keyState = "set"
	}
	paygoKeyState := "unset"
	if c.MiMoPayGoAPIKey != "" {
		paygoKeyState = "set"
	}
	planKeyState := "unset"
	if c.MiMoPlanAPIKey != "" {
		planKeyState = "set"
	}
	cortexKeyState := "unset"
	if c.CortexAPIToken != "" {
		cortexKeyState = "set"
	}
	smtpPassState := "unset"
	if c.SMTPPass != "" {
		smtpPassState = "set"
	}
	afdbPassState := "unset"
	if c.AFDBPass != "" {
		afdbPassState = "set"
	}
	ghappKeyState := "unset"
	if c.GHAppKeyB64 != "" {
		ghappKeyState = "set"
	}
	ghappWebhookState := "unset"
	if c.GHAppWebhookSecret != "" {
		ghappWebhookState = "set"
	}
	return fmt.Sprintf(
		"Config{Version:%d Addr:%s Domain:%s MiMoBaseURL:%s MiMoModel:%s MiMoGruntModel:%s MiMoAPIKey:%s MiMoPayGoKey:%s MiMoPayGoBaseURL:%s MiMoPlanKey:%s MiMoPlanBaseURL:%s LocalBaseURL:%s LocalModel:%s MiMoTemperature:%g MiMoThinking:%s MaxRunTokens:%d PanelSize:%d PanelConcurrency:%d PanelFileSections:%t CompactRulebook:%t VisionEnabled:%t RiskRouting:%t MaxRunsPerDay:%d MaxUploadBytes:%d MaxParseBytes:%d ChunkSize:%d ChunkOverlap:%d RequestTimeoutSec:%d PanelTimeoutSec:%d CortexAPIURL:%s CortexAPIToken:%s WalkerURL:%s WalkTimeoutSec:%d SurrealURL:%s SurrealNS:%s SurrealDB:%s SessionTTLHours:%d SMTPHost:%s SMTPPort:%d SMTPPass:%s AFDBURL:%s AFDBPass:%s AFDBCacheTTLSec:%d GHAppID:%s GHAppKey:%s GHAppWebhookSecret:%s}",
		c.Version, c.Addr, c.Domain, c.MiMoBaseURL, c.MiMoModel, c.MiMoGruntModel,
		keyState, paygoKeyState, c.MiMoPayGoBaseURL, planKeyState, c.MiMoPlanBaseURL, c.LocalBaseURL, c.LocalModel, c.MiMoTemperature, c.MiMoThinking, c.MaxRunTokens, c.PanelSize, c.PanelConcurrency, c.PanelFileSections, c.CompactRulebook, c.VisionEnabled, c.RiskRouting, c.MaxRunsPerDay, c.MaxUploadBytes, c.MaxParseBytes, c.ChunkSize,
		c.ChunkOverlap, c.RequestTimeoutSec, c.PanelTimeoutSec, c.CortexAPIURL, cortexKeyState, c.WalkerURL,
		c.WalkTimeoutSec, c.SurrealURL, c.SurrealNS, c.SurrealDB, c.SessionTTLHours, c.SMTPHost, c.SMTPPort, smtpPassState,
		c.AFDBURL, afdbPassState, c.AFDBCacheTTLSec, c.GHAppID, ghappKeyState, ghappWebhookState,
	)
}
