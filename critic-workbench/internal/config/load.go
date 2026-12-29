package config

// Loading: defaults and environment resolution.

import (
	"os"
	"strconv"
	"strings"
)

// Defaults returns a Config populated with the documented defaults.
func Defaults() Config {
	return Config{
		Version:                         FormatVersion,
		Addr:                            ":8098",
		Domain:                          "critic.alphaflux.net",
		MiMoBaseURL:                     "https://api.xiaomimimo.com/v1",
		MiMoModel:                       "mimo-v2.6-pro",
		MiMoGruntModel:                  "mimo-v2.6-flash",
		MiMoAPIKey:                      "",
		MiMoPayGoBaseURL:                "https://api.xiaomimimo.com/v1",
		MiMoPlanBaseURL:                 "https://token-plan-sgp.xiaomimimo.com/v1",
		LocalBaseURL:                    "http://critics-llama:8092/v1",
		LocalModel:                      "qwen3-4b-critics",
		MiMoTemperature:                 0.1,
		MiMoThinking:                    "enabled",
		MaxRunTokens:                    2000000,
		PanelSize:                       5,
		PanelConcurrency:                5,
		MaxRunsPerDay:                   200,
		MaxUploadBytes:                  64 << 20,
		MaxParseBytes:                   64 << 20,
		ChunkSize:                       4000,
		ChunkOverlap:                    400,
		RequestTimeoutSec:               120,
		PanelTimeoutSec:                 3600,
		ProviderMaxRedirects:            5,
		ProviderDialTimeoutSec:          30,
		PanelCallTimeoutSec:             900,
		PanelUnitTimeoutSec:             1800,
		PanelSectionChars:               60000,
		PanelFileSections:               false,
		CompactRulebook:                 true,
		VisionEnabled:                   false,
		RiskRouting:                     false,
		WalkTimeoutSec:                  120,
		CortexAPIURL:                    "https://cortex.alphaflux.net",
		SurrealURL:                      "http://127.0.0.1:8000",
		SurrealNS:                       "critic",
		SurrealDB:                       "critic",
		SessionTTLHours:                 12,
		SignInCodeTTLSec:                600,
		SMTPPort:                        587,
		AFDBCacheTTLSec:                 60,
		QueueStaleDays:                  14,
		ReviewCommentCap:                50,
		ThinkingBudgetTokens:            8192,
		LocalPanelReplyTokens:           16384,
		LocalReasoningEffort:            "low",
		VerifyFindings:                  true,
		FallbackEnabled:                 true,
		RunMaxAttempts:                  3,
		RetryProbeEnabled:               true,
		RetryProbeTimeoutSec:            10,
		RetryBackoffBaseSec:             15,
		RetryBackoffCapSec:              60,
		RetryProbeWaitMaxSec:            180,
		LocalJudgeThrashMinTokPerSec:    5,
		LocalJudgeThrashMinTokens:       50,
		LocalJudgePrefillFloorTokPerSec: 250,
		FallbackLocalBaseURL:            "http://gpt-oss-llama:8094/v1",
		FallbackLocalModel:              "gpt-oss-20b",
		GapAudit:                        true,
		GapAuditMaxRounds:               2,
		GapAuditShrinkBytes:             1048576,
		RiskLanesEnabled:                false,
		RiskLowMax:                      20,
		RiskMediumMax:                   55,
		RiskNeverLightSurfaces:          "secrets,auth,billing,migrations",
		RiskVetoDelayHours:              24,
		EngineWasmPath:                  "/app/engine/critic_engine.wasm",
		EngineWasmSHA256:                "",
		EngineMaxSnapshotBytes:          16777216,
		EngineMaxMemoryMB:               64,
		EngineTimeoutMS:                 2000,
		EngineMaxMatchesPerRule:         20,
		EngineRegexSizeLimitKB:          64,
		EngineMaxTotalMatches:           100,
		EngineQuarantineMinDisputes:     3,
		EngineQuarantineRate:            0.25,
		VulnDBDir:                       "/var/cache/critic-vuln-db",
		EngineFeedSyncEnabled:           true,
		EngineFeedSyncIntervalMin:       720,
		EngineTokensSavedPerFinding:     250,
		TelemetryEnabled:                false,
		OTLPEndpoint:                    "",
		TelemetryIntervalSec:            60,
		RunLogBudgetBytes:               140 * 1024,
		RunLogBackend:                   "surreal",
		RunLogDir:                       "/var/lib/critic-workbench/run-logs",
		IdempotencyWindowSec:            86400,
		IdempotencyMaxEntries:           10000,
		SandboxEnabled:                  true,
		SandboxEngine:                   "microsandbox",
		SandboxMSBPath:                  "msb",
		SandboxToolchainImage:           "critic-toolchain:latest",
		SandboxCPUs:                     4,
		SandboxMemoryMB:                 4096,
		SandboxPIDLimit:                 512,
		SandboxGateTimeoutSec:           600,
		SandboxRunTimeoutSec:            1800,
		SandboxOutputTailBytes:          8192,
		SandboxMaxPatchBytes:            256 << 10,
		SandboxGuestEnvAllow:            "",
		SandboxGoFetchCmd:               "go mod download",
		SandboxGoBuildCmd:               "go build ./...",
		SandboxGoLintCmd:                "go vet ./...",
		SandboxGoTestCmd:                "go test ./...",
		LogLevel:                        "info",
		AuditPackScriptsDir:             "",
		AuditPackFitTimeoutSec:          180,
		AuditPackCalibTimeoutSec:        180,
		AllowLogCodes:                   false,
		PublicDeployment:                false,
		RepomixCmd:                      "",
		PackPythonCmd:                   "python3",
		PackBundleDir:                   "/var/lib/critic-workbench/pack-bundles",
		PackCheckTimeoutSec:             30,
		PackToolTimeoutSec:              900,
		PackDiffMaxTokens:               40000,
		PackFullRepoBudgetTokens:        600000,
		PackKernelBudgetTokens:          50000,
		PackDiffBudgetTokens:            120000,
		PackSliceBudgetTokens:           400000,
		PackPipelineEnabled:             true,
		TrainExportEnabled:              true,
		IncrementalCheckingEnabled:      true,
		RepoBriefBudgetBytes:            65536,
		RepoBriefPieceBytes:             DefaultRepoBriefPieceBytes,
		RepoBriefLinkCap:                100,
		TrainSourceDir:                  "/var/lib/critic-workbench/critic-logs",
		TrainDatasetDir:                 "/var/lib/critic-workbench/training-datasets",
	}
}

// Load returns Defaults overridden by the environment.
// String values use the CRITIC_ prefix, for example CRITIC_ADDR.
// Integer values that fail to parse keep their default; the bad
// value will still surface if it drives a validated field out of
// range through a parseable override. MiMoAPIKey is read from
// MIMO_API_KEY, without the CRITIC_ prefix, matching the provider
// convention already used by Mimir.
func Load() Config {
	c := Defaults()

	c.Addr = envString("ADDR", c.Addr)
	c.Domain = envString("DOMAIN", c.Domain)
	// MiMoBaseURL follows the provider convention, like the
	// key below: MIMO_BASE_URL with no CRITIC_ prefix, the name
	// the deploy env and every operator note use. (Until
	// 2026-11-07 this line went through envString, which reads
	// CRITIC_MIMO_BASE_URL, a name nothing sets, so the base
	// URL silently stayed at the compiled default no matter
	// what the server env said.) The prefixed name remains as
	// a fallback for older deploy files.
	if v := strings.TrimSpace(os.Getenv("MIMO_BASE_URL")); v != "" {
		c.MiMoBaseURL = v
	} else {
		c.MiMoBaseURL = envString("MIMO_BASE_URL", c.MiMoBaseURL)
	}
	c.MiMoModel = envString("MIMO_MODEL", c.MiMoModel)
	c.MiMoGruntModel = envString("MIMO_GRUNT_MODEL", c.MiMoGruntModel)
	c.MiMoTemperature = envFloat64("MIMO_TEMPERATURE", c.MiMoTemperature)
	c.MiMoThinking = envString("MIMO_THINKING", c.MiMoThinking)
	c.MaxRunTokens = envInt64("MAX_RUN_TOKENS", c.MaxRunTokens)
	if v := strings.TrimSpace(os.Getenv("MIMO_API_KEY")); v != "" {
		c.MiMoAPIKey = v
	}
	// Judge route keys and endpoints (2026-11-14): the two
	// MiMo billing routes carry their own keys, read without
	// the CRITIC_ prefix like MIMO_API_KEY itself; their base
	// URLs and the local judge's address and model ride the
	// usual override names.
	if v := strings.TrimSpace(os.Getenv("MIMO_API_KEY_PAYGO")); v != "" {
		c.MiMoPayGoAPIKey = v
	}
	if v := strings.TrimSpace(os.Getenv("MIMO_API_KEY_PLAN")); v != "" {
		c.MiMoPlanAPIKey = v
	}
	if v := strings.TrimSpace(os.Getenv("MIMO_PAYGO_BASE_URL")); v != "" {
		c.MiMoPayGoBaseURL = v
	} else {
		c.MiMoPayGoBaseURL = envString("MIMO_PAYGO_BASE_URL", c.MiMoPayGoBaseURL)
	}
	if v := strings.TrimSpace(os.Getenv("MIMO_PLAN_BASE_URL")); v != "" {
		c.MiMoPlanBaseURL = v
	} else {
		c.MiMoPlanBaseURL = envString("MIMO_PLAN_BASE_URL", c.MiMoPlanBaseURL)
	}
	c.LocalBaseURL = envString("LOCAL_BASE_URL", c.LocalBaseURL)
	c.LocalModel = envString("LOCAL_MODEL", c.LocalModel)
	if v := strings.TrimSpace(os.Getenv("CORTEX_API_TOKEN")); v != "" {
		c.CortexAPIToken = v
	}

	c.PanelSize = envInt("PANEL_SIZE", c.PanelSize)
	c.PanelConcurrency = envInt("PANEL_CONCURRENCY", c.PanelConcurrency)
	c.MaxRunsPerDay = envInt("MAX_RUNS_PER_DAY", c.MaxRunsPerDay)
	c.MaxUploadBytes = envInt64("MAX_UPLOAD_BYTES", c.MaxUploadBytes)
	c.MaxParseBytes = envInt64("MAX_PARSE_BYTES", c.MaxParseBytes)
	c.ChunkSize = envInt("CHUNK_SIZE", c.ChunkSize)
	c.ChunkOverlap = envInt("CHUNK_OVERLAP", c.ChunkOverlap)
	c.RequestTimeoutSec = envInt("REQUEST_TIMEOUT_SEC", c.RequestTimeoutSec)
	c.PanelTimeoutSec = envInt("PANEL_TIMEOUT_SEC", c.PanelTimeoutSec)
	c.ProviderMaxRedirects = envInt("PROVIDER_MAX_REDIRECTS", c.ProviderMaxRedirects)
	c.ProviderDialTimeoutSec = envInt("PROVIDER_DIAL_TIMEOUT_SEC", c.ProviderDialTimeoutSec)
	c.PanelCallTimeoutSec = envInt("PANEL_CALL_TIMEOUT_SEC", c.PanelCallTimeoutSec)
	c.PanelUnitTimeoutSec = envInt("PANEL_UNIT_TIMEOUT_SEC", c.PanelUnitTimeoutSec)
	c.PanelSectionChars = envInt("PANEL_SECTION_CHARS", c.PanelSectionChars)
	c.PanelFileSections = envBoolDefault("PANEL_FILE_SECTIONS", c.PanelFileSections)
	c.CompactRulebook = envBoolDefault("COMPACT_RULEBOOK", c.CompactRulebook)
	c.VisionEnabled = envBoolDefault("VISION_ENABLED", c.VisionEnabled)
	c.RiskRouting = envBoolDefault("RISK_ROUTING", c.RiskRouting)
	c.WalkerURL = envString("WALKER_URL", c.WalkerURL)
	c.RunnerToolchainDir = envString("RUNNER_TOOLCHAIN_DIR", c.RunnerToolchainDir)
	c.RunnerCargoBinDir = envString("RUNNER_CARGO_BIN_DIR", c.RunnerCargoBinDir)
	c.RunnerFlutterBinDir = envString("RUNNER_FLUTTER_BIN_DIR", c.RunnerFlutterBinDir)
	c.WalkTimeoutSec = envInt("WALK_TIMEOUT_SEC", c.WalkTimeoutSec)
	c.WebDir = envString("WEB_DIR", c.WebDir)
	c.CortexAPIURL = envString("CORTEX_API_URL", c.CortexAPIURL)
	c.SurrealURL = envString("SURREAL_URL", c.SurrealURL)
	c.SurrealUser = envString("SURREAL_USER", c.SurrealUser)
	c.SurrealPass = envString("SURREAL_PASS", c.SurrealPass)
	c.SurrealNS = envString("SURREAL_NS", c.SurrealNS)
	c.SurrealDB = envString("SURREAL_DB", c.SurrealDB)
	c.SessionTTLHours = envInt("SESSION_TTL_HOURS", c.SessionTTLHours)
	c.SignInCodeTTLSec = envInt("SIGNIN_CODE_TTL_SEC", c.SignInCodeTTLSec)
	c.SMTPHost = envString("SMTP_HOST", c.SMTPHost)
	c.SMTPPort = envInt("SMTP_PORT", c.SMTPPort)
	c.SMTPUser = envString("SMTP_USER", c.SMTPUser)
	c.SMTPFrom = envString("SMTP_FROM", c.SMTPFrom)
	if v := strings.TrimSpace(os.Getenv("CRITIC_SMTP_PASS")); v != "" {
		c.SMTPPass = v
	}
	c.AFDBURL = envString("AFDB_URL", c.AFDBURL)
	c.AFDBUser = envString("AFDB_USER", c.AFDBUser)
	c.AFDBCacheTTLSec = envInt("AFDB_CACHE_TTL_SEC", c.AFDBCacheTTLSec)
	c.QueueStaleDays = envInt("QUEUE_STALE_DAYS", c.QueueStaleDays)
	c.ReviewCommentCap = envInt("REVIEW_COMMENT_CAP", c.ReviewCommentCap)
	c.ThinkingBudgetTokens = envInt("THINKING_BUDGET_TOKENS", c.ThinkingBudgetTokens)
	c.LocalPanelReplyTokens = envInt("LOCAL_PANEL_REPLY_TOKENS", c.LocalPanelReplyTokens)
	c.LocalReasoningEffort = envString("LOCAL_REASONING_EFFORT", c.LocalReasoningEffort)
	c.LocalThinking = envString("LOCAL_THINKING", c.LocalThinking)
	c.VerifyFindings = envBoolDefault("VERIFY_FINDINGS", c.VerifyFindings)
	c.FallbackEnabled = envBoolDefault("FALLBACK_ENABLED", c.FallbackEnabled)
	c.RunMaxAttempts = envInt("RUN_MAX_ATTEMPTS", c.RunMaxAttempts)
	c.RetryProbeEnabled = envBoolDefault("RETRY_PROBE_ENABLED", c.RetryProbeEnabled)
	c.RetryProbeTimeoutSec = envInt("RETRY_PROBE_TIMEOUT_SEC", c.RetryProbeTimeoutSec)
	c.RetryBackoffBaseSec = envInt("RETRY_BACKOFF_BASE_SEC", c.RetryBackoffBaseSec)
	c.RetryBackoffCapSec = envInt("RETRY_BACKOFF_CAP_SEC", c.RetryBackoffCapSec)
	c.RetryProbeWaitMaxSec = envInt("RETRY_PROBE_WAIT_MAX_SEC", c.RetryProbeWaitMaxSec)
	c.LocalJudgeThrashMinTokPerSec = envFloat64("LOCAL_JUDGE_THRASH_MIN_TOK_PER_SEC", c.LocalJudgeThrashMinTokPerSec)
	c.LocalJudgeThrashMinTokens = envInt("LOCAL_JUDGE_THRASH_MIN_TOKENS", c.LocalJudgeThrashMinTokens)
	c.LocalJudgePrefillFloorTokPerSec = envFloat64("LOCAL_JUDGE_PREFILL_FLOOR_TOK_PER_SEC", c.LocalJudgePrefillFloorTokPerSec)
	c.FallbackLocalBaseURL = envString("FALLBACK_LOCAL_BASE_URL", c.FallbackLocalBaseURL)
	c.FallbackLocalModel = envString("FALLBACK_LOCAL_MODEL", c.FallbackLocalModel)
	c.GapAudit = envBoolDefault("GAP_AUDIT", c.GapAudit)
	c.GapAuditMaxRounds = envInt("GAP_AUDIT_MAX_ROUNDS", c.GapAuditMaxRounds)
	c.GapAuditShrinkBytes = envInt("GAP_AUDIT_SHRINK_BYTES", c.GapAuditShrinkBytes)
	c.RiskLanesEnabled = envBoolDefault("RISK_LANES_ENABLED", c.RiskLanesEnabled)
	c.RiskLowMax = envInt("RISK_LOW_MAX", c.RiskLowMax)
	c.RiskMediumMax = envInt("RISK_MEDIUM_MAX", c.RiskMediumMax)
	c.RiskNeverLightSurfaces = envString("RISK_NEVER_LIGHT_SURFACES", c.RiskNeverLightSurfaces)
	c.RiskCohortRepos = envString("RISK_COHORT_REPOS", c.RiskCohortRepos)
	c.RiskCohortAuthors = envString("RISK_COHORT_AUTHORS", c.RiskCohortAuthors)
	c.RiskVetoDelayHours = envInt("RISK_VETO_DELAY_HOURS", c.RiskVetoDelayHours)
	c.EngineWasmPath = envString("ENGINE_WASM_PATH", c.EngineWasmPath)
	c.EngineWasmSHA256 = envString("ENGINE_WASM_SHA256", c.EngineWasmSHA256)
	c.EngineMaxSnapshotBytes = envInt("ENGINE_MAX_SNAPSHOT_BYTES", c.EngineMaxSnapshotBytes)
	c.EngineMaxMemoryMB = envInt("ENGINE_MAX_MEMORY_MB", c.EngineMaxMemoryMB)
	c.EngineTimeoutMS = envInt("ENGINE_TIMEOUT_MS", c.EngineTimeoutMS)
	c.EngineMaxMatchesPerRule = envInt("ENGINE_MAX_MATCHES_PER_RULE", c.EngineMaxMatchesPerRule)
	c.EngineRegexSizeLimitKB = envInt("ENGINE_REGEX_SIZE_LIMIT_KB", c.EngineRegexSizeLimitKB)
	c.EngineMaxTotalMatches = envInt("ENGINE_MAX_TOTAL_MATCHES", c.EngineMaxTotalMatches)
	c.EngineQuarantineMinDisputes = envInt("ENGINE_QUARANTINE_MIN_DISPUTES", c.EngineQuarantineMinDisputes)
	c.EngineQuarantineRate = envFloat64("ENGINE_QUARANTINE_RATE", c.EngineQuarantineRate)
	c.VulnDBDir = envString("VULN_DB_DIR", c.VulnDBDir)
	c.EngineFeedSyncEnabled = envBoolDefault("ENGINE_FEED_SYNC", c.EngineFeedSyncEnabled)
	c.EngineFeedSyncIntervalMin = envInt("ENGINE_FEED_SYNC_INTERVAL_MIN", c.EngineFeedSyncIntervalMin)
	c.EngineTokensSavedPerFinding = envInt("ENGINE_TOKENS_SAVED_PER_FINDING", c.EngineTokensSavedPerFinding)
	// Telemetry (Lane 6 item 2): the endpoint rides the
	// standard OpenTelemetry environment name, unprefixed,
	// like MIMO_API_KEY rides its provider name.
	c.TelemetryEnabled = envBoolDefault("TELEMETRY_ENABLED", c.TelemetryEnabled)
	if v := strings.TrimSpace(os.Getenv("OTEL_EXPORTER_OTLP_ENDPOINT")); v != "" {
		c.OTLPEndpoint = v
	}
	c.TelemetryIntervalSec = envInt("TELEMETRY_INTERVAL_SEC", c.TelemetryIntervalSec)
	c.RunLogBudgetBytes = envInt("RUN_LOG_BUDGET_BYTES", c.RunLogBudgetBytes)
	c.RunLogBackend = envString("RUN_LOG_BACKEND", c.RunLogBackend)
	c.RunLogDir = envString("RUN_LOG_DIR", c.RunLogDir)
	c.IdempotencyWindowSec = envInt("IDEMPOTENCY_WINDOW_SEC", c.IdempotencyWindowSec)
	c.IdempotencyMaxEntries = envInt("IDEMPOTENCY_MAX_ENTRIES", c.IdempotencyMaxEntries)
	c.LogLevel = envString("LOG_LEVEL", c.LogLevel)
	c.AuditPackScriptsDir = envString("AUDIT_PACK_SCRIPTS_DIR", c.AuditPackScriptsDir)
	c.AuditPackFitTimeoutSec = envInt("AUDIT_PACK_FIT_TIMEOUT_SEC", c.AuditPackFitTimeoutSec)
	c.AuditPackCalibTimeoutSec = envInt("AUDIT_PACK_CALIB_TIMEOUT_SEC", c.AuditPackCalibTimeoutSec)
	// Gate run ID (Lane 6 item 8): the env wins; the image
	// stamp is the fallback; neither means unstamped.
	c.GateRunID = envString("GATE_RUN_ID", c.GateRunID)
	if c.GateRunID == "" {
		if b, rerr := os.ReadFile(GateRunIDStampPath); rerr == nil {
			c.GateRunID = strings.TrimSpace(string(b))
		}
	}
	// AllowLogCodes accepts the numeric form as well as the
	// house true/false: the critic record that specifies
	// this knob names it as CRITIC_ALLOW_LOG_CODES=1, and
	// an operator following the record literally must get
	// the state the record promises, never a silent miss.
	switch strings.ToLower(strings.TrimSpace(os.Getenv(EnvPrefix + "ALLOW_LOG_CODES"))) {
	case "1", "true":
		c.AllowLogCodes = true
	case "0", "false":
		c.AllowLogCodes = false
	}
	c.PublicDeployment = envBoolDefault("PUBLIC_DEPLOYMENT", c.PublicDeployment)
	// Audit pack build (pack-fed program Lane B). The
	// scripts directory loader line lives with Lane A's
	// keys above; the directory is shared by design.
	c.RepomixCmd = envString("REPOMIX_CMD", c.RepomixCmd)
	c.PackPythonCmd = envString("PACK_PYTHON_CMD", c.PackPythonCmd)
	c.PackBundleDir = envString("PACK_BUNDLE_DIR", c.PackBundleDir)
	c.PackCheckTimeoutSec = envInt("PACK_CHECK_TIMEOUT_SEC", c.PackCheckTimeoutSec)
	c.PackToolTimeoutSec = envInt("PACK_TOOL_TIMEOUT_SEC", c.PackToolTimeoutSec)
	c.PackDiffMaxTokens = envInt("PACK_DIFF_MAX_TOKENS", c.PackDiffMaxTokens)
	c.PackFullRepoBudgetTokens = envInt("PACK_FULL_REPO_BUDGET_TOKENS", c.PackFullRepoBudgetTokens)
	c.PackKernelBudgetTokens = envInt("PACK_KERNEL_BUDGET_TOKENS", c.PackKernelBudgetTokens)
	c.PackDiffBudgetTokens = envInt("PACK_DIFF_BUDGET_TOKENS", c.PackDiffBudgetTokens)
	c.PackSliceBudgetTokens = envInt("PACK_SLICE_BUDGET_TOKENS", c.PackSliceBudgetTokens)
	c.PackPipelineEnabled = envBoolDefault("PACK_PIPELINE_ENABLED", c.PackPipelineEnabled)
	c.TrainExportEnabled = envBoolDefault("TRAIN_EXPORT_ENABLED", c.TrainExportEnabled)
	c.IncrementalCheckingEnabled = envBoolDefault("INCREMENTAL_CHECKING_ENABLED", c.IncrementalCheckingEnabled)
	c.RepoBriefBudgetBytes = envInt("REPO_BRIEF_BUDGET_BYTES", c.RepoBriefBudgetBytes)
	c.RepoBriefPieceBytes = envInt("REPO_BRIEF_PIECE_BYTES", c.RepoBriefPieceBytes)
	c.RepoBriefLinkCap = envInt("REPO_BRIEF_LINK_CAP", c.RepoBriefLinkCap)
	c.TrainSourceDir = envString("TRAIN_SOURCE_DIR", c.TrainSourceDir)
	c.TrainDatasetDir = envString("TRAIN_DATASET_DIR", c.TrainDatasetDir)
	c.SandboxEnabled = envBoolDefault("SANDBOX_ENABLED", c.SandboxEnabled)
	c.SandboxEngine = envString("SANDBOX_ENGINE", c.SandboxEngine)
	c.SandboxMSBPath = envString("SANDBOX_MSB_PATH", c.SandboxMSBPath)
	c.SandboxToolchainImage = envString("SANDBOX_TOOLCHAIN_IMAGE", c.SandboxToolchainImage)
	c.SandboxCPUs = envInt("SANDBOX_CPUS", c.SandboxCPUs)
	c.SandboxMemoryMB = envInt("SANDBOX_MEMORY_MB", c.SandboxMemoryMB)
	c.SandboxPIDLimit = envInt("SANDBOX_PID_LIMIT", c.SandboxPIDLimit)
	c.SandboxGateTimeoutSec = envInt("SANDBOX_GATE_TIMEOUT_SEC", c.SandboxGateTimeoutSec)
	c.SandboxRunTimeoutSec = envInt("SANDBOX_RUN_TIMEOUT_SEC", c.SandboxRunTimeoutSec)
	c.SandboxOutputTailBytes = envInt("SANDBOX_OUTPUT_TAIL_BYTES", c.SandboxOutputTailBytes)
	c.SandboxMaxPatchBytes = envInt("SANDBOX_MAX_PATCH_BYTES", c.SandboxMaxPatchBytes)
	c.SandboxGuestEnvAllow = envString("SANDBOX_GUEST_ENV_ALLOW", c.SandboxGuestEnvAllow)
	c.SandboxGoFetchCmd = envString("SANDBOX_GO_FETCH_CMD", c.SandboxGoFetchCmd)
	c.SandboxGoBuildCmd = envString("SANDBOX_GO_BUILD_CMD", c.SandboxGoBuildCmd)
	c.SandboxGoLintCmd = envString("SANDBOX_GO_LINT_CMD", c.SandboxGoLintCmd)
	c.SandboxGoTestCmd = envString("SANDBOX_GO_TEST_CMD", c.SandboxGoTestCmd)
	if v := strings.TrimSpace(os.Getenv("CRITIC_AFDB_PASS")); v != "" {
		c.AFDBPass = v
	}
	c.GHAppID = envString("GHAPP_ID", c.GHAppID)
	if v := strings.TrimSpace(os.Getenv("CRITIC_GHAPP_KEY_B64")); v != "" {
		c.GHAppKeyB64 = v
	}
	if v := strings.TrimSpace(os.Getenv("CRITIC_GHAPP_WEBHOOK_SECRET")); v != "" {
		c.GHAppWebhookSecret = v
	}
	c.ResultsGHAppID = envString("RESULTS_GHAPP_ID", c.ResultsGHAppID)
	if v := strings.TrimSpace(os.Getenv("CRITIC_RESULTS_GHAPP_KEY_B64")); v != "" {
		c.ResultsGHAppKeyB64 = v
	}

	return c
}

func envString(name, fallback string) string {
	if v := strings.TrimSpace(os.Getenv(EnvPrefix + name)); v != "" {
		return v
	}
	return fallback
}

func envInt(name string, fallback int) int {
	raw := strings.TrimSpace(os.Getenv(EnvPrefix + name))
	if raw == "" {
		return fallback
	}
	v, err := strconv.Atoi(raw)
	if err != nil {
		return fallback
	}
	return v
}

// envBoolDefault reads a boolean env value ("true" or
// "false", case-insensitive); anything else, including an
// unset variable, keeps the fallback.
func envBoolDefault(name string, fallback bool) bool {
	raw := strings.TrimSpace(os.Getenv(EnvPrefix + name))
	switch strings.ToLower(raw) {
	case "true":
		return true
	case "false":
		return false
	}
	return fallback
}

func envFloat64(name string, fallback float64) float64 {
	raw := strings.TrimSpace(os.Getenv(EnvPrefix + name))
	if raw == "" {
		return fallback
	}
	v, err := strconv.ParseFloat(raw, 64)
	if err != nil {
		return fallback
	}
	return v
}

func envInt64(name string, fallback int64) int64 {
	raw := strings.TrimSpace(os.Getenv(EnvPrefix + name))
	if raw == "" {
		return fallback
	}
	v, err := strconv.ParseInt(raw, 10, 64)
	if err != nil {
		return fallback
	}
	return v
}
