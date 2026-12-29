package config

// Validation: the cross-field refusal rules.

import (
	"errors"
	"fmt"
	"net/url"
	"strconv"
	"strings"
)

// Validate reports every problem with the configuration, not just
// the first one. It returns nil when the configuration is usable.
func (c Config) Validate() error {
	var errs []error

	if c.Version != FormatVersion {
		errs = append(errs, fmt.Errorf("config: version = %d, want %d", c.Version, FormatVersion))
	}
	if strings.TrimSpace(c.Addr) == "" {
		errs = append(errs, errors.New("config: Addr must not be empty"))
	}
	if strings.TrimSpace(c.Domain) == "" {
		errs = append(errs, errors.New("config: Domain must not be empty"))
	}
	if strings.TrimSpace(c.MiMoBaseURL) == "" {
		errs = append(errs, errors.New("config: MiMoBaseURL must not be empty"))
	}
	if strings.TrimSpace(c.MiMoModel) == "" {
		errs = append(errs, errors.New("config: MiMoModel must not be empty"))
	}
	if strings.TrimSpace(c.MiMoGruntModel) == "" {
		errs = append(errs, errors.New("config: MiMoGruntModel must not be empty"))
	}
	for _, pair := range []struct{ name, url string }{
		{"MiMoPayGoBaseURL", c.MiMoPayGoBaseURL},
		{"MiMoPlanBaseURL", c.MiMoPlanBaseURL},
		{"LocalBaseURL", c.LocalBaseURL},
	} {
		if strings.TrimSpace(pair.url) == "" {
			errs = append(errs, fmt.Errorf("config: %s must not be empty", pair.name))
		} else if !strings.HasPrefix(pair.url, "http://") && !strings.HasPrefix(pair.url, "https://") {
			errs = append(errs, fmt.Errorf("config: %s = %q, must be an http(s) URL", pair.name, pair.url))
		}
	}
	if strings.TrimSpace(c.LocalModel) == "" {
		errs = append(errs, errors.New("config: LocalModel must not be empty"))
	}
	if c.PanelSize < 5 {
		errs = append(errs, fmt.Errorf("config: PanelSize = %d, must be at least 5 (a full panel seats five or more identical critics)", c.PanelSize))
	}
	if c.PanelConcurrency < 1 || c.PanelConcurrency > c.PanelSize {
		errs = append(errs, fmt.Errorf("config: PanelConcurrency = %d, must be between 1 and PanelSize (%d)", c.PanelConcurrency, c.PanelSize))
	}
	if c.MaxRunsPerDay <= 0 {
		errs = append(errs, fmt.Errorf("config: MaxRunsPerDay = %d, must be positive", c.MaxRunsPerDay))
	}
	if c.RunMaxAttempts < 1 || c.RunMaxAttempts > 5 {
		errs = append(errs, fmt.Errorf("config: RunMaxAttempts = %d, must be between 1 and 5", c.RunMaxAttempts))
	}
	if c.RetryProbeTimeoutSec < 0 {
		errs = append(errs, fmt.Errorf("config: RetryProbeTimeoutSec = %d, must not be negative", c.RetryProbeTimeoutSec))
	}
	if c.RetryBackoffBaseSec < 0 {
		errs = append(errs, fmt.Errorf("config: RetryBackoffBaseSec = %d, must not be negative", c.RetryBackoffBaseSec))
	}
	if c.RetryBackoffCapSec < 0 {
		errs = append(errs, fmt.Errorf("config: RetryBackoffCapSec = %d, must not be negative", c.RetryBackoffCapSec))
	}
	if c.RetryBackoffBaseSec > 0 && c.RetryBackoffCapSec > 0 && c.RetryBackoffCapSec < c.RetryBackoffBaseSec {
		errs = append(errs, fmt.Errorf("config: RetryBackoffCapSec = %d, must not be below RetryBackoffBaseSec (%d): the first backoff step would already exceed the cap, so the cap could never shape the wait", c.RetryBackoffCapSec, c.RetryBackoffBaseSec))
	}
	if c.RetryProbeWaitMaxSec < 0 {
		errs = append(errs, fmt.Errorf("config: RetryProbeWaitMaxSec = %d, must not be negative", c.RetryProbeWaitMaxSec))
	}
	if c.LocalJudgeThrashMinTokPerSec < 0 {
		errs = append(errs, fmt.Errorf("config: LocalJudgeThrashMinTokPerSec = %v, must not be negative", c.LocalJudgeThrashMinTokPerSec))
	}
	if c.LocalJudgeThrashMinTokens < 0 {
		errs = append(errs, fmt.Errorf("config: LocalJudgeThrashMinTokens = %d, must not be negative", c.LocalJudgeThrashMinTokens))
	}
	if c.LocalJudgePrefillFloorTokPerSec < 0 {
		errs = append(errs, fmt.Errorf("config: LocalJudgePrefillFloorTokPerSec = %v, must not be negative", c.LocalJudgePrefillFloorTokPerSec))
	}
	if c.MiMoThinking != "enabled" && c.MiMoThinking != "disabled" {
		errs = append(errs, fmt.Errorf("config: MiMoThinking = %q, must be enabled or disabled", c.MiMoThinking))
	}
	if c.MiMoTemperature < 0 || c.MiMoTemperature > 2 {
		errs = append(errs, fmt.Errorf("config: MiMoTemperature = %v, must be between 0 and 2", c.MiMoTemperature))
	}
	if c.MaxRunTokens <= 0 {
		errs = append(errs, fmt.Errorf("config: MaxRunTokens = %d, must be positive", c.MaxRunTokens))
	}
	if c.MaxUploadBytes <= 0 {
		errs = append(errs, fmt.Errorf("config: MaxUploadBytes = %d, must be positive", c.MaxUploadBytes))
	}
	if c.MaxParseBytes <= 0 {
		errs = append(errs, fmt.Errorf("config: MaxParseBytes = %d, must be positive", c.MaxParseBytes))
	}
	if c.ChunkSize <= 0 {
		errs = append(errs, fmt.Errorf("config: ChunkSize = %d, must be positive", c.ChunkSize))
	}
	if c.ChunkOverlap < 0 || c.ChunkOverlap >= c.ChunkSize {
		errs = append(errs, fmt.Errorf("config: ChunkOverlap = %d, must be >= 0 and < ChunkSize (%d)", c.ChunkOverlap, c.ChunkSize))
	}
	if c.RequestTimeoutSec <= 0 {
		errs = append(errs, fmt.Errorf("config: RequestTimeoutSec = %d, must be positive", c.RequestTimeoutSec))
	}
	if c.PanelTimeoutSec <= 0 {
		errs = append(errs, fmt.Errorf("config: PanelTimeoutSec = %d, must be positive", c.PanelTimeoutSec))
	}
	if c.PanelCallTimeoutSec <= 0 {
		errs = append(errs, fmt.Errorf("config: PanelCallTimeoutSec = %d, must be positive", c.PanelCallTimeoutSec))
	}
	if c.PanelUnitTimeoutSec <= 0 {
		errs = append(errs, fmt.Errorf("config: PanelUnitTimeoutSec = %d, must be positive", c.PanelUnitTimeoutSec))
	}
	// Deadline nesting (gate fix round 2, 2026-12-04): the
	// per-call and per-unit contexts nest inside the whole-run
	// context, so a call or unit budget at or above the run
	// budget can never fire: the run deadline always lands
	// first and the inner seam is dead. The shipped defaults
	// honor the nesting (call 900 and unit 1800 inside run
	// 3600), but positivity alone let an env combination
	// recreate the dead seams silently while the server
	// booted clean. Refuse the combination by name at boot,
	// the same cross-field shape as the ChunkOverlap check
	// above.
	if c.PanelTimeoutSec > 0 && c.PanelCallTimeoutSec >= c.PanelTimeoutSec {
		errs = append(errs, fmt.Errorf("config: PanelCallTimeoutSec = %d, must be below PanelTimeoutSec (%d): the per-call deadline nests inside the whole-run deadline, so a call budget at or above the run budget could never fire", c.PanelCallTimeoutSec, c.PanelTimeoutSec))
	}
	if c.PanelTimeoutSec > 0 && c.PanelUnitTimeoutSec >= c.PanelTimeoutSec {
		errs = append(errs, fmt.Errorf("config: PanelUnitTimeoutSec = %d, must be below PanelTimeoutSec (%d): the per-unit deadline nests inside the whole-run deadline, so a unit budget at or above the run budget could never fire", c.PanelUnitTimeoutSec, c.PanelTimeoutSec))
	}
	// The third nesting pair (gate fix round 3, 2026-12-04):
	// the per-call context is created from the per-unit
	// context (the chunked dispatch nests call inside unit
	// inside run), so a call budget at or above the unit
	// budget is just as dead as one at or above the run
	// budget: the unit deadline always lands first. The two
	// checks above compare each inner budget only against
	// the run budget, so CRITIC_PANEL_CALL_TIMEOUT_SEC=2000
	// with CRITIC_PANEL_UNIT_TIMEOUT_SEC=1800 booted clean
	// and the per-call seam never fired inside a unit.
	if c.PanelUnitTimeoutSec > 0 && c.PanelCallTimeoutSec >= c.PanelUnitTimeoutSec {
		errs = append(errs, fmt.Errorf("config: PanelCallTimeoutSec = %d, must be below PanelUnitTimeoutSec (%d): the per-call deadline nests inside the per-unit deadline, so a call budget at or above the unit budget could never fire", c.PanelCallTimeoutSec, c.PanelUnitTimeoutSec))
	}
	if c.PanelSectionChars <= 0 {
		errs = append(errs, fmt.Errorf("config: PanelSectionChars = %d, must be positive", c.PanelSectionChars))
	}
	if c.WalkTimeoutSec <= 0 {
		errs = append(errs, fmt.Errorf("config: WalkTimeoutSec = %d, must be positive", c.WalkTimeoutSec))
	}
	if c.WalkerURL != "" && !strings.HasPrefix(c.WalkerURL, "http://") && !strings.HasPrefix(c.WalkerURL, "https://") {
		errs = append(errs, fmt.Errorf("config: WalkerURL = %q, must be empty or an http(s) URL", c.WalkerURL))
	}
	if strings.TrimSpace(c.CortexAPIURL) == "" {
		errs = append(errs, errors.New("config: CortexAPIURL must not be empty"))
	}
	if strings.TrimSpace(c.SurrealURL) == "" {
		errs = append(errs, errors.New("config: SurrealURL must not be empty"))
	}
	if strings.TrimSpace(c.SurrealNS) == "" {
		errs = append(errs, errors.New("config: SurrealNS must not be empty"))
	}
	if strings.TrimSpace(c.SurrealDB) == "" {
		errs = append(errs, errors.New("config: SurrealDB must not be empty"))
	}
	if c.SessionTTLHours <= 0 {
		errs = append(errs, fmt.Errorf("config: SessionTTLHours = %d, must be positive", c.SessionTTLHours))
	}
	if c.SignInCodeTTLSec <= 0 {
		errs = append(errs, fmt.Errorf("config: SignInCodeTTLSec = %d, must be positive", c.SignInCodeTTLSec))
	}
	if c.ProviderMaxRedirects <= 0 {
		errs = append(errs, fmt.Errorf("config: ProviderMaxRedirects = %d, must be positive", c.ProviderMaxRedirects))
	}
	if c.ProviderDialTimeoutSec <= 0 {
		errs = append(errs, fmt.Errorf("config: ProviderDialTimeoutSec = %d, must be positive", c.ProviderDialTimeoutSec))
	}
	if c.QueueStaleDays <= 0 {
		errs = append(errs, fmt.Errorf("config: QueueStaleDays = %d, must be positive", c.QueueStaleDays))
	}
	if c.ReviewCommentCap <= 0 {
		errs = append(errs, fmt.Errorf("config: ReviewCommentCap = %d, must be positive", c.ReviewCommentCap))
	}
	if c.LocalPanelReplyTokens <= 0 {
		errs = append(errs, fmt.Errorf("config: LocalPanelReplyTokens = %d, must be positive", c.LocalPanelReplyTokens))
	}
	switch c.LocalReasoningEffort {
	case "", "none", "low", "medium", "high":
	default:
		errs = append(errs, fmt.Errorf("config: LocalReasoningEffort = %q, must be one of none, low, medium, high, or empty", c.LocalReasoningEffort))
	}
	switch c.LocalThinking {
	case "", "enabled", "disabled":
	default:
		errs = append(errs, fmt.Errorf("config: LocalThinking = %q, must be one of enabled, disabled, or empty", c.LocalThinking))
	}
	if c.SMTPPort < 1 || c.SMTPPort > 65535 {
		errs = append(errs, fmt.Errorf("config: SMTPPort = %d, must be between 1 and 65535", c.SMTPPort))
	}
	afdbSet := 0
	for _, v := range []string{c.AFDBURL, c.AFDBUser, c.AFDBPass} {
		if strings.TrimSpace(v) != "" {
			afdbSet++
		}
	}
	if afdbSet != 0 && afdbSet != 3 {
		errs = append(errs, errors.New("config: the AlphaFlux grant source values must be set together or not at all (CRITIC_AFDB_URL, CRITIC_AFDB_USER, CRITIC_AFDB_PASS)"))
	}
	if c.AFDBURL != "" && !strings.HasPrefix(c.AFDBURL, "http://") && !strings.HasPrefix(c.AFDBURL, "https://") {
		errs = append(errs, fmt.Errorf("config: AFDBURL = %q, must be empty or an http(s) URL", c.AFDBURL))
	}
	if c.AFDBCacheTTLSec <= 0 {
		errs = append(errs, fmt.Errorf("config: AFDBCacheTTLSec = %d, must be positive", c.AFDBCacheTTLSec))
	}
	ghappSet := 0
	for _, v := range []string{c.GHAppID, c.GHAppKeyB64} {
		if strings.TrimSpace(v) != "" {
			ghappSet++
		}
	}
	if ghappSet != 0 && ghappSet != 2 {
		errs = append(errs, errors.New("config: the GitHub App values must be set together or not at all (CRITIC_GHAPP_ID, CRITIC_GHAPP_KEY_B64)"))
	}
	resultsSet := 0
	for _, v := range []string{c.ResultsGHAppID, c.ResultsGHAppKeyB64} {
		if strings.TrimSpace(v) != "" {
			resultsSet++
		}
	}
	if resultsSet != 0 && resultsSet != 2 {
		errs = append(errs, errors.New("config: the results GitHub App values must be set together or not at all (CRITIC_RESULTS_GHAPP_ID, CRITIC_RESULTS_GHAPP_KEY_B64)"))
	}
	if c.GHAppID != "" {
		if _, err := strconv.ParseInt(strings.TrimSpace(c.GHAppID), 10, 64); err != nil {
			errs = append(errs, fmt.Errorf("config: GHAppID = %q, must be the app's numeric id", c.GHAppID))
		}
	}
	if c.RiskLowMax < 0 || c.RiskLowMax >= c.RiskMediumMax || c.RiskMediumMax > 100 {
		errs = append(errs, fmt.Errorf("config: RiskLowMax (%d) and RiskMediumMax (%d) must satisfy 0 <= RiskLowMax < RiskMediumMax <= 100", c.RiskLowMax, c.RiskMediumMax))
	}
	if c.RiskVetoDelayHours < 1 || c.RiskVetoDelayHours > 168 {
		errs = append(errs, fmt.Errorf("config: RiskVetoDelayHours = %d, must be between 1 and 168", c.RiskVetoDelayHours))
	}
	if c.EngineMaxSnapshotBytes < 1024 || c.EngineMaxSnapshotBytes > 268435456 {
		errs = append(errs, fmt.Errorf("config: EngineMaxSnapshotBytes = %d, must be between 1024 and 268435456", c.EngineMaxSnapshotBytes))
	}
	if c.EngineMaxMemoryMB < 1 || c.EngineMaxMemoryMB > 4096 {
		errs = append(errs, fmt.Errorf("config: EngineMaxMemoryMB = %d, must be between 1 and 4096", c.EngineMaxMemoryMB))
	}
	if c.EngineTimeoutMS < 1 || c.EngineTimeoutMS > 600000 {
		errs = append(errs, fmt.Errorf("config: EngineTimeoutMS = %d, must be between 1 and 600000", c.EngineTimeoutMS))
	}
	if c.EngineMaxMatchesPerRule < 1 || c.EngineMaxMatchesPerRule > 10000 {
		errs = append(errs, fmt.Errorf("config: EngineMaxMatchesPerRule = %d, must be between 1 and 10000", c.EngineMaxMatchesPerRule))
	}
	if c.EngineRegexSizeLimitKB < 1 || c.EngineRegexSizeLimitKB > 65536 {
		errs = append(errs, fmt.Errorf("config: EngineRegexSizeLimitKB = %d, must be between 1 and 65536", c.EngineRegexSizeLimitKB))
	}
	if c.EngineMaxTotalMatches < 1 || c.EngineMaxTotalMatches > 1000000 {
		errs = append(errs, fmt.Errorf("config: EngineMaxTotalMatches = %d, must be between 1 and 1000000", c.EngineMaxTotalMatches))
	}
	if c.EngineQuarantineMinDisputes < 1 || c.EngineQuarantineMinDisputes > 1000 {
		errs = append(errs, fmt.Errorf("config: EngineQuarantineMinDisputes = %d, must be between 1 and 1000", c.EngineQuarantineMinDisputes))
	}
	if c.EngineQuarantineRate <= 0 || c.EngineQuarantineRate > 1 {
		errs = append(errs, fmt.Errorf("config: EngineQuarantineRate = %v, must be greater than 0 and at most 1", c.EngineQuarantineRate))
	}
	// Telemetry (Lane 6 item 2, Critic 9, 2026-12-07): a
	// malformed collector endpoint is refused at boot, never
	// discovered as silent export failures, and the switch
	// cannot be on without somewhere to send.
	if ep := strings.TrimSpace(c.OTLPEndpoint); ep != "" {
		u, perr := url.Parse(ep)
		if perr != nil || (u.Scheme != "http" && u.Scheme != "https") || u.Host == "" {
			errs = append(errs, fmt.Errorf("config: OTLPEndpoint = %q, must be an absolute http(s) URL naming a collector host", ep))
		}
	} else if c.TelemetryEnabled {
		errs = append(errs, errors.New("config: TelemetryEnabled is on but OTLPEndpoint (OTEL_EXPORTER_OTLP_ENDPOINT) is empty"))
	}
	if c.TelemetryIntervalSec < 1 {
		errs = append(errs, fmt.Errorf("config: TelemetryIntervalSec = %d, must be positive", c.TelemetryIntervalSec))
	}
	if c.RunLogBudgetBytes < 1024 {
		errs = append(errs, fmt.Errorf("config: RunLogBudgetBytes = %d, must be at least 1024", c.RunLogBudgetBytes))
	}
	if c.RepoBriefBudgetBytes < 2048 {
		errs = append(errs, fmt.Errorf("config: RepoBriefBudgetBytes = %d, must be at least 2048 (a brief must hold its standing sources and at least one close entry)", c.RepoBriefBudgetBytes))
	}
	if c.RepoBriefPieceBytes < 256 {
		errs = append(errs, fmt.Errorf("config: RepoBriefPieceBytes = %d, must be at least 256", c.RepoBriefPieceBytes))
	}
	// The budget must also hold the largest brief the
	// seed can produce: one piece per standing source
	// plus the framing. The per-key floors cannot see
	// the combination: a 2048 budget with a 4096 piece
	// passes key by key, yet the seed head alone carries
	// one piece per source and the brief fold never
	// folds the head, so such a brief sits over its
	// stated cap from birth and stays there.
	if min := BriefSeedSourceCount*c.RepoBriefPieceBytes + BriefSeedFramingBytes; c.RepoBriefBudgetBytes < min {
		errs = append(errs, fmt.Errorf("config: RepoBriefBudgetBytes = %d, must be at least %d to hold the largest brief the seed can produce (%d standing sources at RepoBriefPieceBytes = %d each, plus %d bytes of framing); raise RepoBriefBudgetBytes or lower RepoBriefPieceBytes", c.RepoBriefBudgetBytes, min, BriefSeedSourceCount, c.RepoBriefPieceBytes, BriefSeedFramingBytes))
	}
	if c.RepoBriefLinkCap < 1 {
		errs = append(errs, fmt.Errorf("config: RepoBriefLinkCap = %d, must be at least 1", c.RepoBriefLinkCap))
	}
	// Run log store backend (Wave 2 Lane J, 2026-12-09):
	// the operator switch behind internal/logstore. An
	// unknown value is refused here by name, at boot, so
	// the store can never silently fall back to a backend
	// the operator did not choose.
	switch strings.ToLower(strings.TrimSpace(c.RunLogBackend)) {
	case "surreal", "files", "memory":
	default:
		errs = append(errs, fmt.Errorf("config: RunLogBackend = %q, must be surreal, files, or memory", c.RunLogBackend))
	}
	if c.IdempotencyWindowSec < 1 {
		errs = append(errs, fmt.Errorf("config: IdempotencyWindowSec = %d, must be positive", c.IdempotencyWindowSec))
	}
	if c.IdempotencyMaxEntries < 1 {
		errs = append(errs, fmt.Errorf("config: IdempotencyMaxEntries = %d, must be positive", c.IdempotencyMaxEntries))
	}
	// Audit pack judge fit (Lane A, pack-fed program,
	// 2026-12-09): the fit timeout must be positive. The
	// scripts directory is NOT refused here even when set
	// but missing on disk: the judge shelf reports itself
	// unconfigured through its doors instead, so a
	// deployment without the toolkit copied in still boots
	// (see the field's comment in config.go).
	if c.AuditPackFitTimeoutSec < 1 {
		errs = append(errs, fmt.Errorf("config: AuditPackFitTimeoutSec = %d, must be positive", c.AuditPackFitTimeoutSec))
	}
	// Audit pack calibration (Lane C, pack-fed program,
	// 2026-12-09): the calibration timeout must be positive,
	// on the same terms as the fit timeout above.
	if c.AuditPackCalibTimeoutSec < 1 {
		errs = append(errs, fmt.Errorf("config: AuditPackCalibTimeoutSec = %d, must be positive", c.AuditPackCalibTimeoutSec))
	}
	switch strings.ToLower(strings.TrimSpace(c.LogLevel)) {
	case "debug", "info", "warn", "error":
	default:
		errs = append(errs, fmt.Errorf("config: LogLevel = %q, must be one of debug, info, warn, error", c.LogLevel))
	}
	// Code logging (Lane 6 item 10): a public deployment
	// never boots with sign-in codes flowing to its logs.
	if c.AllowLogCodes && c.PublicProfile() {
		errs = append(errs, errors.New("config: AllowLogCodes (CRITIC_ALLOW_LOG_CODES) is on for a public deployment; sign-in codes must never be written to a public server's logs"))
	}
	// Audit pack build (pack-fed program Lane B): an empty
	// AuditPackScriptsDir is the unconfigured state, not an
	// error; the budgets and timeouts the module runs under
	// must be positive whenever they are read.
	if strings.TrimSpace(c.PackBundleDir) == "" {
		errs = append(errs, errors.New("config: PackBundleDir must not be empty"))
	}
	if strings.TrimSpace(c.PackPythonCmd) == "" {
		errs = append(errs, errors.New("config: PackPythonCmd must not be empty"))
	}
	for _, pair := range []struct {
		name string
		val  int
	}{
		{"PackCheckTimeoutSec", c.PackCheckTimeoutSec},
		{"PackToolTimeoutSec", c.PackToolTimeoutSec},
		{"PackDiffMaxTokens", c.PackDiffMaxTokens},
		{"PackFullRepoBudgetTokens", c.PackFullRepoBudgetTokens},
		{"PackKernelBudgetTokens", c.PackKernelBudgetTokens},
		{"PackDiffBudgetTokens", c.PackDiffBudgetTokens},
		{"PackSliceBudgetTokens", c.PackSliceBudgetTokens},
	} {
		if pair.val <= 0 {
			errs = append(errs, fmt.Errorf("config: %s = %d, must be positive", pair.name, pair.val))
		}
	}

	// Sandbox stage (Lane F): the caps are hard limits a
	// runaway guest dies against, so every one must be a
	// real positive bound, and the per-run budget must be
	// able to hold at least one whole gate.
	switch strings.ToLower(strings.TrimSpace(c.SandboxEngine)) {
	case "microsandbox", "firecracker":
	default:
		errs = append(errs, fmt.Errorf("config: SandboxEngine = %q, must be microsandbox or firecracker", c.SandboxEngine))
	}
	if strings.TrimSpace(c.SandboxMSBPath) == "" {
		errs = append(errs, errors.New("config: SandboxMSBPath must not be empty"))
	}
	if strings.TrimSpace(c.SandboxToolchainImage) == "" {
		errs = append(errs, errors.New("config: SandboxToolchainImage must not be empty"))
	}
	if c.SandboxCPUs < 1 {
		errs = append(errs, fmt.Errorf("config: SandboxCPUs = %d, must be positive", c.SandboxCPUs))
	}
	if c.SandboxMemoryMB < 1 {
		errs = append(errs, fmt.Errorf("config: SandboxMemoryMB = %d, must be positive", c.SandboxMemoryMB))
	}
	if c.SandboxPIDLimit < 1 {
		errs = append(errs, fmt.Errorf("config: SandboxPIDLimit = %d, must be positive", c.SandboxPIDLimit))
	}
	if c.SandboxGateTimeoutSec < 1 {
		errs = append(errs, fmt.Errorf("config: SandboxGateTimeoutSec = %d, must be positive", c.SandboxGateTimeoutSec))
	}
	if c.SandboxRunTimeoutSec < c.SandboxGateTimeoutSec {
		errs = append(errs, fmt.Errorf("config: SandboxRunTimeoutSec = %d, must not be below SandboxGateTimeoutSec (%d): one gate could never finish inside one run", c.SandboxRunTimeoutSec, c.SandboxGateTimeoutSec))
	}
	if c.SandboxOutputTailBytes < 256 {
		errs = append(errs, fmt.Errorf("config: SandboxOutputTailBytes = %d, must be at least 256", c.SandboxOutputTailBytes))
	}
	if c.SandboxMaxPatchBytes < 1 {
		errs = append(errs, fmt.Errorf("config: SandboxMaxPatchBytes = %d, must be positive", c.SandboxMaxPatchBytes))
	}
	if strings.TrimSpace(c.SandboxGoBuildCmd) == "" {
		errs = append(errs, errors.New("config: SandboxGoBuildCmd must not be empty (the build gate is the stage's first proof)"))
	}

	return errors.Join(errs...)
}
