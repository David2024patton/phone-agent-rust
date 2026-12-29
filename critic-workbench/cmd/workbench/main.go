// Command workbench is the Cortex Critic Workbench server binary.
//
// It wires config, diag, auth, store, web, and the agent access layer:
// an MCP endpoint at /mcp plus /api/login and /api/keys, so AI agents
// can use the workbench under the same site accounts as humans
// (PLAN S10). Bootstrap accounts come from the environment only:
// CRITIC_ADMIN_EMAIL / CRITIC_ADMIN_PASSWORD create the david admin,
// CRITIC_USER_EMAIL / CRITIC_USER_PASSWORD create the chris user.
// Human sign-in is by email code (codelogin.go); bootstrap passwords
// are account seed material only, never a sign-in path for people,
// and are never logged and never stored in this repo.
package main

import (
	"context"
	"criticworkbench/internal/traindata"
	"criticworkbench/internal/webapi"
	"errors"
	"fmt"
	"log"
	"net/http"
	"os"
	"path/filepath"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/acctdoors"
	"criticworkbench/internal/auth"
	"criticworkbench/internal/calib"
	"criticworkbench/internal/config"
	"criticworkbench/internal/cortexclient"
	"criticworkbench/internal/cortexdoors"
	"criticworkbench/internal/dashdoors"
	"criticworkbench/internal/debugdoors"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/enginedoors"
	"criticworkbench/internal/ghapp"
	"criticworkbench/internal/ghdoors"
	"criticworkbench/internal/ghinstall"
	"criticworkbench/internal/grants"
	"criticworkbench/internal/idempotency"
	"criticworkbench/internal/judgedoors"
	"criticworkbench/internal/judgefit"
	"criticworkbench/internal/learnings"
	"criticworkbench/internal/learnoutdoors"
	"criticworkbench/internal/limit"
	"criticworkbench/internal/mailer"
	"criticworkbench/internal/mcp"
	"criticworkbench/internal/metrics"
	"criticworkbench/internal/outcomes"
	"criticworkbench/internal/packbuild"
	"criticworkbench/internal/packroute"
	"criticworkbench/internal/persist"
	"criticworkbench/internal/progress"
	"criticworkbench/internal/prpending"
	"criticworkbench/internal/queue"
	"criticworkbench/internal/queuedoors"
	"criticworkbench/internal/repostate"
	"criticworkbench/internal/rulebook"
	"criticworkbench/internal/ruleengine"
	"criticworkbench/internal/runexec"
	"criticworkbench/internal/sandboxdoors"
	"criticworkbench/internal/settingsdoors"
	"criticworkbench/internal/staging"
	"criticworkbench/internal/store"
	"criticworkbench/internal/surveysvc"
	"criticworkbench/internal/uploaddoors"
	"criticworkbench/internal/walk"
	"criticworkbench/internal/walkdoors"
	"criticworkbench/internal/web"
)

func main() {
	cfg := config.Load()
	logger := diag.New("workbench")
	if err := cfg.Validate(); err != nil {
		logger.Refuse("workbench", "config_invalid", "refusing to start", "error", err.Error())
		log.Fatalf("workbench: invalid config: %v", err)
	}
	// The boot log level (Lane 6 item 6, Critic 9,
	// 2026-12-07): CRITIC_LOG_LEVEL sets where the output
	// level starts; the LevelVar behind it is what
	// PUT /api/admin/log-level moves at runtime. Validate
	// has already refused a bad name, so a parse failure
	// here is unreachable and stays silent by design.
	if lvl, lerr := diag.ParseLevel(cfg.LogLevel); lerr == nil {
		logger.SetLevel(lvl)
	}
	handler, authStore, _ := buildServer(cfg, logger)
	bootstrapAccounts(authStore, logger)
	// Boot-time check of the walk timeout invariant across the
	// two config surfaces (CRITIC_WALK_TIMEOUT_SEC here,
	// WALKER_TIMEOUT_SEC in the walker): a short probe of the
	// walker's /healthz, warning only, never fatal.
	budgetCtx, budgetCancel := context.WithTimeout(context.Background(), 5*time.Second)
	walkdoors.CheckWalkBudget(budgetCtx, walk.New(cfg.WalkerURL, cfg.WalkTimeout(), logger), logger)
	budgetCancel()
	// The gate run that cleared this build (Lane 6 item 8):
	// named in the boot log, or "unstamped" when the image
	// carries no stamp, never an invented ID.
	gateRunID := cfg.GateRunID
	if gateRunID == "" {
		gateRunID = "unstamped"
	}
	logger.Info("workbench", "starting", "Cortex Critic Workbench starting",
		"addr", cfg.Addr, "domain", cfg.Domain, "mimo_model", cfg.MiMoModel,
		"panel_size", cfg.PanelSize, "mimo_key", keyState(cfg.MiMoAPIKey),
		"cortex_key", keyState(cfg.CortexAPIToken),
		"gate_run_id", gateRunID,
		"mcp", "https://"+cfg.Domain+"/mcp")
	srv := &http.Server{
		Addr:              cfg.Addr,
		Handler:           handler,
		ReadHeaderTimeout: 10 * time.Second,
	}
	if err := srv.ListenAndServe(); err != nil {
		logger.Error("workbench", "serve_failed", "server stopped", "error", err.Error())
		log.Fatalf("workbench: %v", err)
	}
}

func keyState(key string) string {
	if key == "" {
		return "unset"
	}
	return "set"
}

// buildServer assembles the full HTTP surface. It is separate from
// main so tests can smoke the real wiring without binding a port.
func buildServer(cfg config.Config, logger *diag.Logger) (http.Handler, *auth.Store, *store.Memory) {
	handler, authStore, runs, _ := buildServerApp(cfg, logger)
	return handler, authStore, runs
}

// buildServerApp is buildServer's body, additionally
// returning the constructed app (gate fix round 8,
// 2026-12-05): the production wiring that happens on the
// app after its construction (the retry gate's probe
// seam, the boot recovery launch seam) is asserted by
// the wiring test, which needs the app itself; the
// handler-only callers keep the original signature.
func buildServerApp(cfg config.Config, logger *diag.Logger) (http.Handler, *auth.Store, *store.Memory, *app) {
	authStore := auth.NewStore()
	// The sign-in code lifetime comes from the named setting
	// (config SignInCodeTTLSec, env CRITIC_SIGNIN_CODE_TTL_SEC),
	// not the store's compiled default (the CODE-HARD-001 fix,
	// 2026-12-09). The mailer below gets the same value, so the
	// email, the pages, and the store's enforcement all read
	// the one setting.
	authStore.SetCodeTTL(cfg.SignInCodeTTL())
	// The auth store's diagnostic seam (Store.Logger) is wired
	// here, where production builds the store: without it the
	// store's own refusal and verdict lines (the reserved-owner
	// refusal and owner uniquification above all) are dropped
	// in production, and only tests that assign the field ever
	// see them (security gate round, 2026-12-04). The lines
	// ride the app logger under the auth module, the same
	// diag channel SetPersister's persistence refusals use.
	authStore.Logger = func(format string, args ...any) {
		logger.Info("auth", "store_line", fmt.Sprintf(format, args...))
	}
	runs := store.NewMemory()
	persist.AttachPersistence(cfg, logger, authStore, runs)
	hub := progress.NewHub()
	cortex := &cortexclient.Client{BaseURL: cfg.CortexAPIURL, APIKey: cfg.CortexAPIToken}
	uploads := staging.NewService(staging.Options{
		Log:           logger.WithModule("staging"),
		MaxParseBytes: maxParseBytes(cfg),
	})
	persist.AttachUploadsPersistence(cfg, logger, uploads)
	settingsdoors.Attach(cfg, logger)
	runexec.AttachProviderProfiles(cfg, logger)
	judgedoors.Attach(cfg, logger)
	judgefit.Attach(cfg, logger)
	calib.Attach(cfg, logger)
	packroute.Attach(cfg, logger)
	traindata.Attach(cfg, logger)
	repostate.Attach(cfg, logger)
	sandboxdoors.Attach(cfg, logger)
	runexec.AttachResultEmail(cfg, logger)
	surveysvc.AttachSurveyStore(cfg, logger)
	attachUserData(cfg, logger)
	rb, rbErr := rulebook.Load(logger)
	if rbErr != nil {
		logger.Error("workbench", "rulebook_unavailable", "critic rulebook failed validation; the panel runs without checklist validation or rulebook prompt context", "error", rbErr.Error())
	}
	codeMailer, mailerKind := mailer.New(mailer.Config{
		Host: cfg.SMTPHost, Port: cfg.SMTPPort, User: cfg.SMTPUser,
		Pass: cfg.SMTPPass, From: cfg.SMTPFrom,
		AllowLogCodes: cfg.AllowLogCodes,
		CodeTTL:       cfg.SignInCodeTTL(),
	}, logger)
	logger.Info("auth", mailerKind, "sign-in code delivery path selected", "mailer", mailerKind, "smtp_host", cfg.SMTPHost)
	grantChecker := acctdoors.NewGrantChecker(cfg, logger)
	ghinstallStore := ghinstall.New(logger)
	persist.AttachGHInstallPersistence(cfg, logger, ghinstallStore)
	prpendingStore := prpending.New(logger)
	persist.AttachPRPendingPersistence(cfg, logger, prpendingStore)
	queueSeenStore := queue.NewSeenStore(logger)
	persist.AttachQueueSeenPersistence(cfg, logger, queueSeenStore)
	learningStore := learnings.New(logger)
	persist.AttachLearningPersistence(cfg, logger, learningStore)
	// GitHub App identity (TODO T-H.12): built only when the
	// server env carries both halves of the config (config
	// validation already refused a partial set). A key that does
	// not parse is a loud boot refusal on the diag channel and
	// the server runs dormant, exactly as if unconfigured, so a
	// bad paste can never take the whole workbench down.
	var ghMinter *ghapp.Minter
	if cfg.GHAppConfigured() {
		m, merr := ghapp.New(cfg.GHAppID, cfg.GHAppKeyB64, logger)
		if merr != nil {
			logger.Refuse("ghapp", "ghapp_config_invalid", "GitHub App identity configured but unusable; private repo fetches stay dormant", "error", merr.Error())
		} else {
			ghMinter = m
			logger.Info("ghapp", "ghapp_ready", "GitHub App identity ready for private repo fetches", "app_id", cfg.GHAppID)
		}
	}
	// Results GitHub App identity (TODO T-H.14): same build
	// discipline as the read app. Dormant until its own id and
	// key land in the server env.
	var resultsMinter *ghapp.Minter
	if cfg.ResultsGHAppConfigured() {
		m, merr := ghapp.New(cfg.ResultsGHAppID, cfg.ResultsGHAppKeyB64, logger)
		if merr != nil {
			logger.Refuse("ghapp", "results_ghapp_config_invalid", "results GitHub App identity configured but unusable; results filing stays dormant", "error", merr.Error())
		} else {
			resultsMinter = m
			logger.Info("ghapp", "results_ghapp_ready", "results GitHub App identity ready for results filing", "app_id", cfg.ResultsGHAppID)
		}
	}
	app := &app{cfg: cfg, log: logger, auth: authStore, runs: runs, hub: hub, cortex: cortex, uploads: uploads, loginLimiter: limit.LoginLimiterFromEnv(), mailer: codeMailer, mailKind: mailerKind, rulebook: rb, shots: walkdoors.AttachShots(cfg, logger), walker: walk.New(cfg.WalkerURL, cfg.WalkTimeout(), logger), grants: grantChecker, ghapp: ghMinter, ghinstall: ghinstallStore, resultsGhapp: resultsMinter, learnings: learningStore, prpending: prpendingStore, queueSeen: queueSeenStore, outcomes: learnoutdoors.AttachOutcomes(cfg, logger), engine: runexec.AttachEngine(cfg, logger), engineSnapshots: runexec.AttachEngineSnapshots(cfg, logger), idem: idempotency.New(cfg.IdempotencyWindow(), cfg.IdempotencyMaxEntries)}
	app.rex = runexec.New(app, cfg, logger, runs, hub)
	app.rex.AttachJudgeProbe()
	app.rex.AttachPackPipeline()
	// The retry gate's judge health probe (run_retry_probe.go)
	// is wired here, where production builds the app: without
	// it the probe seam stays nil and retries relaunch
	// immediately, so only tests that assign the seam ever
	// exercise the wait (reliability fix, 2026-12-05; the
	// same wiring discipline as the auth store Logger above).
	// The OpenTelemetry metrics export (Lane 6 item 2,
	// metrics_wiring.go) is attached here on the same
	// discipline: with the settings switch off the attach is
	// a quiet no-op, and direct test constructions carry a
	// nil exporter, which observeCallMetric treats as off.
	app.metrics = attachMetrics(cfg, logger)
	// Code logging posture (Lane 6 item 10): every boot
	// with sign-in code log delivery allowed names it at
	// Warn, so the state is a decision on the record, never
	// a surprise found later in a log that contains a code.
	// Config validation has already refused this state on
	// a public deployment.
	if cfg.AllowLogCodes {
		logger.Warn("workbench", "log_codes_allowed", "sign-in codes will be written to the server log when no SMTP is configured (CRITIC_ALLOW_LOG_CODES is on); this must never be on for a public deployment", "allow_log_codes", true)
	}
	// The boot recovery launch (run_retry_recovery.go) is
	// wired here on the same discipline: the launch seam
	// stays nil in direct test constructions, and the
	// persist-healthy block below launches through it.

	// Mail self-check at boot (mail_settings_api.go): a dead
	// sending path becomes a diag refusal immediately, not a
	// user complaint at the sign-in screen.
	if _, ok := codeMailer.(mailer.Prober); ok {
		go app.settingsDoors().RunMailProbe(context.Background())
	}

	// Grant source self-check at boot (grant_shadow.go), same
	// spirit: a configured but unreachable AlphaFlux database
	// is a boot diag refusal. A no-op while the source is off.
	go app.acctDoors().RunGrantProbe(context.Background())

	// Threat-feed sync (TODO T-I.16): a boot pass plus the
	// configured interval, turning the vuln DB cache's
	// malicious-package entries into engine rules. A quiet
	// no-op when the engine is off or the sync is disabled.
	app.engineDoors().StartFeedSync(context.Background())

	reg := mcp.NewRegistry()
	// The canonical tool set lives in internal/mcp: the S10 set
	// plus the critic_* family (David's MCP front door,
	// 2026-11-07). Owner-scoped by construction and byte-matched
	// against the REST handlers by its own tests.
	if err := mcp.RegisterTools(reg, mcp.ToolDeps{
		Runs: app.runs, Progress: app.hub, Cortex: app.cortex,
		PanelSize: cfg.PanelSize,
		Rulebook:  app.rulebook,
		WalkFacts: app.walkFactsForExport,
		// The start seams carry the authenticated account's ID
		// from the MCP Principal (TODO T-H.25): the creation path
		// resolves the account's saved provider profile by it.
		// Passing "" here was the bug that sent MCP-started runs
		// to the server default route regardless of the profile.
		StartRun: func(ctx context.Context, userID, owner, sourceType, source, path, model, thinking, mode string) (store.Run, error) {
			return app.runExec().StartRunMode(owner, sourceType, source, userID, path, model, thinking, mode)
		},
		StartPair: func(ctx context.Context, userID, owner, sourceType, source, companionType, companionSource, path, model, thinking, mode string) (store.Run, error) {
			return app.runExec().StartRunPairMode(owner, sourceType, source, companionType, companionSource, userID, path, model, thinking, mode)
		},
		StartDiff: func(ctx context.Context, userID, owner, sourceType, source string, prNumber int, baseRef, headRef, model, thinking, mode string) (store.Run, error) {
			return app.runExec().StartRunDiffMode(owner, sourceType, source, userID, prNumber, baseRef, headRef, model, thinking, mode)
		},
		FinishPanel: func(ctx context.Context, owner, runID string) (store.Run, []int, error) {
			return app.runExec().FinishRunPanel(owner, runID)
		},
		StartSingle: func(ctx context.Context, userID, owner, sourceType, source string, criticID int) (store.Run, error) {
			return app.runExec().StartRunCritics(owner, sourceType, source, userID, []int{criticID})
		},
		StartUpload: app.uploadDoors().StartUploadGate,
		Idempotency: app.idem,
	}); err != nil {
		logger.Refuse("workbench", "tool_register_failed", "canonical tool set did not register", "error", err.Error())
	}

	if persist.PersistHealthy.Load() {
		// Run watchdog (run_watchdog.go): runs hydrated in a
		// live state belong to a process that no longer exists;
		// fail them now, then keep sweeping so a live hang is
		// reaped inside its budget instead of hanging forever.
		if n := app.runExec().ReapStaleRuns(0); n > 0 {
			logger.Refuse("runs", "run_reaped_boot", "orphaned live runs were failed at boot", "count", n)
		}
		// Boot recovery for owed retries
		// (run_retry_recovery.go): a restart during a
		// failed run's retry probe park leaves the run
		// failed with its RetryPending stamp standing;
		// finish that processing so the retry launches
		// (through the probe gate again) or the run
		// exhausts with its one failure email. It runs
		// in its own goroutine, alongside serving (gate
		// fix round 3, 2026-12-05): a recovered run
		// re-runs the probe gate, and while the judge is
		// down that wait can run to the full configured
		// budget per run, so a synchronous pass here
		// would hold startup, and the watchdog loop's
		// start below, hostage in exactly the judge-down
		// conditions the recovery exists for. Its
		// interleaves with live traffic are guarded by
		// the failure stripe (held across the finish
		// door's whole takeover too, gate fix round 5),
		// the post-wait stamp revalidation under it, and
		// the finish door's unconditional stamp clear
		// (run_retry_recovery.go). The launch rides the
		// app seam wired above (gate fix round 8,
		// 2026-12-05), so the wiring itself is asserted
		// by the wiring test.
		app.runExec().LaunchBootRecovery()
		go app.runExec().RunWatchdogLoop()
	}

	mux := http.NewServeMux()
	mux.Handle("GET /api/setup/status", http.HandlerFunc(app.acctDoors().HandleSetupStatus))
	mux.Handle("GET /setup", http.HandlerFunc(app.acctDoors().HandleSetupGet))
	mux.Handle("POST /setup", rateLimitHandler(limit.SetupLimiterFromEnv(), logger, "setup", "setup_rate_limited", http.HandlerFunc(app.acctDoors().HandleSetupPost)))
	mux.Handle("POST /api/login", http.HandlerFunc(app.acctDoors().HandleLogin))
	mux.Handle("POST /api/login/code", http.HandlerFunc(app.acctDoors().HandleLoginCode))
	mux.Handle("POST /api/logout", http.HandlerFunc(app.acctDoors().HandleLogout))
	mux.Handle("GET /auth/link", http.HandlerFunc(app.acctDoors().HandleAuthLink))
	mux.Handle("POST /api/signup", http.HandlerFunc(app.acctDoors().HandleSignup))
	mux.Handle("POST /api/signup/code", http.HandlerFunc(app.acctDoors().HandleSignupCode))
	mux.Handle("GET /api/people", http.HandlerFunc(app.acctDoors().HandlePeople))
	mux.Handle("GET /api/me", http.HandlerFunc(app.acctDoors().HandleGetMe))
	mux.Handle("PATCH /api/me", http.HandlerFunc(app.acctDoors().HandlePatchMe))
	mux.Handle("POST /api/me/avatar", http.HandlerFunc(app.acctDoors().HandleUploadAvatar))
	mux.Handle("GET /api/me/avatar", http.HandlerFunc(app.acctDoors().HandleGetMyAvatar))
	mux.Handle("GET /api/people/{id}/avatar", http.HandlerFunc(app.acctDoors().HandleGetPersonAvatar))
	mux.Handle("PUT /api/settings/mimo", http.HandlerFunc(app.settingsDoors().HandlePutMiMoSetting))
	mux.Handle("GET /api/settings/mimo", http.HandlerFunc(app.settingsDoors().HandleGetMiMoSetting))
	mux.Handle("GET /api/settings/mail", http.HandlerFunc(app.settingsDoors().HandleGetMailSetting))
	mux.Handle("POST /api/settings/mail/test", http.HandlerFunc(app.settingsDoors().HandleTestMailSetting))
	mux.Handle("PUT /api/me/github", http.HandlerFunc(app.settingsDoors().HandlePutGitHubToken))
	mux.Handle("PUT /api/me/provider", http.HandlerFunc(app.settingsDoors().HandlePutProviderProfile))
	mux.Handle("GET /api/me/provider", http.HandlerFunc(app.settingsDoors().HandleGetProviderProfile))
	mux.Handle("POST /api/github/installations", http.HandlerFunc(app.ghDoors().HandleBindGitHubInstallation))
	mux.Handle("GET /api/github/installations", http.HandlerFunc(app.ghDoors().HandleListGitHubInstallations))
	mux.Handle("DELETE /api/github/installations/{id}", http.HandlerFunc(app.ghDoors().HandleDeleteGitHubInstallation))
	mux.Handle("POST /api/github/results-installation", http.HandlerFunc(app.ghDoors().HandleBindResultsInstallation))
	mux.Handle("GET /api/github/results-installation", http.HandlerFunc(app.ghDoors().HandleGetResultsInstallation))
	mux.Handle("DELETE /api/github/results-installation", http.HandlerFunc(app.ghDoors().HandleDeleteResultsInstallation))
	mux.Handle("POST /api/github/webhook", http.HandlerFunc(app.ghDoors().HandleGitHubWebhook))
	mux.Handle("POST /github/webhook", http.HandlerFunc(app.ghDoors().HandleGitHubWebhook))
	mux.Handle("GET /api/me/github", http.HandlerFunc(app.settingsDoors().HandleGetGitHubToken))
	mux.Handle("GET /api/dashboard", http.HandlerFunc(app.dashDoors().HandleDashboard))
	mux.Handle("POST /api/keys", http.HandlerFunc(app.acctDoors().HandleCreateKey))
	mux.Handle("POST /api/admin/users", http.HandlerFunc(app.acctDoors().HandleAdminCreateUser))
	mux.Handle("POST /api/admin/keys", http.HandlerFunc(app.acctDoors().HandleAdminCreateKey))
	mux.Handle("GET /api/admin/judge-route", http.HandlerFunc(app.judgeDoors().HandleGetJudgeRoute))
	mux.Handle("PUT /api/admin/judge-route", http.HandlerFunc(app.judgeDoors().HandlePutJudgeRoute))
	mux.Handle("POST /api/admin/judge-fits", http.HandlerFunc(app.judgeFitDoors().HandleCreateFit))
	mux.Handle("GET /api/admin/judge-fits", http.HandlerFunc(app.judgeFitDoors().HandleListFits))
	mux.Handle("GET /api/admin/judge-fits/{id}", http.HandlerFunc(app.judgeFitDoors().HandleGetFit))
	mux.Handle("POST /api/admin/judge-fits/{id}/drift-check", http.HandlerFunc(app.judgeFitDoors().HandleDriftCheck))
	mux.Handle("GET /api/admin/sandbox-stage", http.HandlerFunc(app.sandboxDoors().HandleGetSandboxStage))
	mux.Handle("PUT /api/admin/sandbox-stage", http.HandlerFunc(app.sandboxDoors().HandlePutSandboxStage))
	mux.Handle("GET /api/admin/sandbox-gate-runs", http.HandlerFunc(app.sandboxDoors().HandleListSandboxGateRuns))
	mux.Handle("GET /api/admin/log-level", http.HandlerFunc(app.debugDoors().HandleGetLogLevel))
	mux.Handle("PUT /api/admin/log-level", http.HandlerFunc(app.debugDoors().HandlePutLogLevel))
	mux.Handle("GET /api/admin/result-email-recipients", http.HandlerFunc(app.runExec().HandleGetResultEmailRecipients))
	mux.Handle("PUT /api/admin/result-email-recipients", http.HandlerFunc(app.runExec().HandlePutResultEmailRecipients))
	mux.Handle("GET /api/admin/engine/rules", http.HandlerFunc(app.engineDoors().HandleListEngineRules))
	mux.Handle("PATCH /api/admin/engine/rules/{id}", http.HandlerFunc(app.engineDoors().HandlePatchEngineRule))
	mux.Handle("DELETE /api/admin/engine/rules/{id}", http.HandlerFunc(app.engineDoors().HandleDeleteEngineRule))
	mux.Handle("GET /api/admin/engine/stats", http.HandlerFunc(app.engineDoors().HandleEngineStats))
	mux.Handle("GET /api/admin/engine/bundle.json", http.HandlerFunc(app.engineDoors().HandleEngineBundle))
	mux.Handle("GET /api/admin/engine/roi", http.HandlerFunc(app.engineDoors().HandleEngineROI))
	mux.Handle("GET /api/admin/engine/feed-sync", http.HandlerFunc(app.engineDoors().HandleGetEngineFeedSync))
	mux.Handle("POST /api/admin/engine/feed-sync", http.HandlerFunc(app.engineDoors().HandlePostEngineFeedSync))
	mux.Handle("POST /api/admin/pack-bundles", http.HandlerFunc(app.packDoors().HandleCreateBundle))
	mux.Handle("GET /api/admin/pack-bundles/{id}", http.HandlerFunc(app.packDoors().HandleGetBundle))
	mux.Handle("POST /api/admin/pack-calibrations", http.HandlerFunc(app.calibDoors().HandleCreateCalibration))
	mux.Handle("GET /api/admin/pack-calibrations", http.HandlerFunc(app.calibDoors().HandleListCalibrations))
	mux.Handle("GET /api/admin/pack-calibrations/{id}", http.HandlerFunc(app.calibDoors().HandleGetCalibration))
	mux.Handle("GET /api/admin/pack-pipeline", http.HandlerFunc(app.packPipelineDoors().HandleGetPackPipeline))
	mux.Handle("PUT /api/admin/pack-pipeline", http.HandlerFunc(app.packPipelineDoors().HandlePutPackPipeline))
	mux.Handle("GET /api/admin/train-export", http.HandlerFunc(app.trainExportDoors().HandleGetTrainExport))
	mux.Handle("PUT /api/admin/train-export", http.HandlerFunc(app.trainExportDoors().HandlePutTrainExport))
	mux.Handle("POST /api/admin/train-export/export", http.HandlerFunc(app.trainExportDoors().HandlePostTrainExport))
	mux.Handle("GET /api/admin/repo-state", http.HandlerFunc(app.repoStateDoors().HandleGetRepoState))
	mux.Handle("GET /api/admin/repo-state/brief", http.HandlerFunc(app.repoStateDoors().HandleGetRepoBrief))
	mux.Handle("GET /api/admin/incremental-checking", http.HandlerFunc(app.repoStateDoors().HandleGetIncremental))
	mux.Handle("PUT /api/admin/incremental-checking", http.HandlerFunc(app.repoStateDoors().HandlePutIncremental))
	mux.Handle("GET /api/keys", http.HandlerFunc(app.acctDoors().HandleListKeys))
	mux.Handle("DELETE /api/keys", http.HandlerFunc(app.acctDoors().HandleRevokeKey))
	mux.Handle("DELETE /api/keys/{id}", http.HandlerFunc(app.acctDoors().HandleRevokeKey))
	mux.Handle("GET /api/cortex/search", http.HandlerFunc(app.cortexDoors().HandleCortexSearch))
	mux.Handle("GET /api/cortex/graph", http.HandlerFunc(app.cortexDoors().HandleCortexGraph))
	mux.Handle("GET /api/panel/status", http.HandlerFunc(app.judgeDoors().HandlePanelStatus))
	mux.Handle("POST /api/runs", http.HandlerFunc(app.runExec().HandleCreateRun))
	mux.Handle("GET /api/runs", http.HandlerFunc(app.runExec().HandleListRuns))
	mux.Handle("GET /api/runs/{id}", http.HandlerFunc(app.runExec().HandleGetRun))
	mux.Handle("GET /api/runs/{id}/progress", http.HandlerFunc(app.runExec().HandleRunProgress))
	mux.Handle("POST /api/runs/{id}/finish", http.HandlerFunc(app.runExec().HandleFinishRun))
	mux.Handle("POST /api/runs/{id}/learnings", http.HandlerFunc(app.learnOutDoors().HandleCreateLearning))
	mux.Handle("GET /api/repos/learnings", http.HandlerFunc(app.learnOutDoors().HandleListLearnings))
	mux.Handle("DELETE /api/repos/learnings/{id}", http.HandlerFunc(app.learnOutDoors().HandleDeleteLearning))
	mux.Handle("GET /api/queue", http.HandlerFunc(app.queueDoors().HandleGetQueue))
	mux.Handle("POST /api/queue/{pendingID}/start", http.HandlerFunc(app.queueDoors().HandleQueueStart))
	mux.Handle("POST /api/queue/{runID}/seen", http.HandlerFunc(app.queueDoors().HandleQueueSeen))
	mux.Handle("GET /api/runs/{id}/export", http.HandlerFunc(app.runExec().HandleRunExport))
	mux.Handle("GET /api/runs/{id}/screenshots", http.HandlerFunc(app.walkDoors().HandleRunScreenshots))
	mux.Handle("GET /api/runs/{id}/screenshots/{name}", http.HandlerFunc(app.walkDoors().HandleRunScreenshot))
	mux.Handle("POST /api/runs/{id}/outcomes", http.HandlerFunc(app.learnOutDoors().HandleCreateOutcome))
	mux.Handle("GET /api/runs/{id}/outcomes", http.HandlerFunc(app.learnOutDoors().HandleListOutcomes))
	mux.Handle("GET /api/runs/{id}/logs", http.HandlerFunc(app.runExec().HandleGetRunLogs))
	mux.Handle("POST /api/uploads", http.HandlerFunc(app.uploadDoors().HandleCreateUpload))
	mux.Handle("GET /api/uploads", http.HandlerFunc(app.uploadDoors().HandleListUploads))
	mux.Handle("GET /api/uploads/{id}", http.HandlerFunc(app.uploadDoors().HandleGetUpload))
	mux.Handle("POST /api/uploads/{id}/submit", http.HandlerFunc(app.uploadDoors().HandleSubmitUpload))
	mux.Handle("/mcp", rateLimitHandler(limit.MCPLimiterFromEnv(), logger, "mcp", "mcp_rate_limited", mcp.NewHandler(reg, app, mcp.WithErrorLog(logger))))
	webHandler := web.NewHandler()
	mux.Handle("/healthz", webHandler)
	// /debug sits behind admin authentication (audit 2026-10-29,
	// finding 12); /healthz and the landing stay public. The
	// handler is the app's own (debug_api.go, Lane 6 item 1):
	// it serves the diag snapshot and event ring, replacing the
	// placeholder counters internal/web used to answer with.
	mux.Handle("/debug", app.requireAdminHandler(http.HandlerFunc(app.debugDoors().HandleDebug)))
	if spaDir := flutterDir(cfg); spaDir != "" {
		logger.Info("workbench", "flutter_ui", "serving Flutter web build", "dir", spaDir)
		mux.Handle("/", spaHandler(spaDir))
	} else {
		mux.Handle("/", webHandler)
	}
	// The request diagnostic wraps the whole mux (Lane 6
	// item 7, request_log.go): every request gets an ID and
	// exactly one http_request event.
	return app.requestLogMiddleware(mux), authStore, runs, app
}

// maxParseBytes converts the config parse cap (int64 bytes) to the
// staging service's int field, clamped to the platform int range
// so a huge configured cap cannot wrap negative on a 32-bit build.
func maxParseBytes(cfg config.Config) int {
	if cfg.MaxParseBytes > int64(^uint(0)>>1) {
		return int(^uint(0) >> 1)
	}
	return int(cfg.MaxParseBytes)
}

// flutterDir returns cfg.WebDir when it holds a real Flutter build
// (index.html present), else empty so the Go template fallback
// serves. A configured-but-missing build is a deploy mistake and is
// logged as such rather than silently swallowing the UI.
func flutterDir(cfg config.Config) string {
	if cfg.WebDir == "" {
		return ""
	}
	if _, err := os.Stat(filepath.Join(cfg.WebDir, "index.html")); err != nil {
		return ""
	}
	return cfg.WebDir
}

func bootstrapAccounts(s *auth.Store, logger *diag.Logger) {
	bootstrapOne(s, logger, auth.OwnerDavid, auth.RoleAdmin, "CRITIC_ADMIN_EMAIL", "CRITIC_ADMIN_PASSWORD")
	bootstrapOne(s, logger, auth.OwnerChris, auth.RoleUser, "CRITIC_USER_EMAIL", "CRITIC_USER_PASSWORD")
}

func bootstrapOne(s *auth.Store, logger *diag.Logger, owner auth.Owner, role auth.Role, emailEnv, passEnv string) {
	email, pass := os.Getenv(emailEnv), os.Getenv(passEnv)
	if email == "" || pass == "" {
		return
	}
	u, err := s.CreateUserProvisioned(owner, email, role, pass)
	if err != nil {
		logger.Refuse("workbench", "bootstrap_failed", "bootstrap account not created", "owner", string(owner), "error", err.Error())
		return
	}
	if err := s.SetApproved(u.ID, true); err != nil {
		logger.Refuse("workbench", "bootstrap_approve_failed", "bootstrap account not approved", "owner", string(owner))
		return
	}
	logger.Info("workbench", "bootstrap_account", "bootstrap account ready", "owner", string(owner), "user_id", u.ID)
}

type app struct {
	rex          *runexec.Engine
	ghd          *ghdoors.Service
	upld         *uploaddoors.Service
	dashd        *dashdoors.Service
	survey       *surveysvc.Service
	walkd        *walkdoors.Service
	learnd       *learnoutdoors.Service
	queued       *queuedoors.Service
	setd         *settingsdoors.Service
	ctxd         *cortexdoors.Service
	acct         *acctdoors.Service
	eng          *enginedoors.Service
	judge        *judgedoors.Service
	jfit         *judgefit.Service
	sbxd         *sandboxdoors.Service
	dbg          *debugdoors.Service
	packd        *packbuild.Service
	cald         *calib.Service
	packr        *packroute.Service
	traind       *traindata.Service
	repost       *repostate.Doors
	cfg          config.Config
	log          *diag.Logger
	auth         *auth.Store
	runs         *store.Memory
	hub          *progress.Hub
	cortex       *cortexclient.Client
	uploads      *staging.Service
	loginLimiter *limit.Limiter
	// acctOnce guards the lazy build of acct in acctDoors():
	// the doors are built on first use, and first use can
	// arrive from concurrent requests (or concurrent test
	// goroutines against a directly constructed app), so the
	// bare nil check raced. The Once makes the build happen
	// exactly once and publishes the result to every caller.
	acctOnce sync.Once
	// metrics is the OpenTelemetry exporter (Lane 6 item 2,
	// internal/metrics), attached by buildServerApp through
	// attachMetrics. Nil in direct test constructions and
	// disabled unless the telemetry settings switch is on;
	// observeCallMetric no-ops in both states.
	metrics *metrics.Exporter
	// idem is the run-creation replay window (API contracts
	// lane item 36, Critic 5, 2026-12-07): Idempotency-Key on
	// POST /api/runs and client_request_id on the MCP run
	// tools consult the same store, wired by buildServerApp
	// from config. Nil in direct test constructions, where
	// idempotency is simply off.
	idem *idempotency.Store
	// mailer delivers email sign-in codes (codelogin.go). Built
	// in buildServer from the CRITIC_SMTP_* config; nil in direct
	// test constructions, where codeMailer substitutes the log
	// fallback.
	mailer mailer.Mailer
	// mailKind is the boot mailer kind (mailer.KindSMTP or
	// KindLogFallback). The mail self-check outcome lives on
	// the settings doors service, which owns the mail doors.
	mailKind string
	// rulebook is the loaded Critic rulebook bundle (PLAN S13):
	// it feeds the panel prompt and the gate's checklist
	// validation. Nil only when the embedded bundle failed
	// validation at boot, which Load already refused loudly; the
	// panel then runs degraded (categories still gate, checklist
	// citations drop as unknown) rather than not running at all.
	rulebook *rulebook.Rulebook
	outcomes *outcomes.Store
	// engine is the deterministic rule engine bridge (TODO
	// T-I.5/T-I.9), or nil when the engine is unavailable
	// (no artifact, or a failed SHA-256 pin); runs then
	// proceed without engine findings.
	engine *ruleengine.Bridge
	// engineSnapshots stores each run's engine snapshot
	// (ccw_engine_snapshot) so the self-learning loop can
	// auto-verify candidates against the exact snapshot a
	// finding came from (TODO T-I.10). Nil only in tests
	// that build the app by hand.
	engineSnapshots *ruleengine.SnapshotStore
	// shots stores live walk screenshots (PLAN S13, TODO T-E.4);
	// walker is the client for the walker sidecar. The client is
	// always built: unconfigured when CRITIC_WALKER_URL is empty,
	// and doWalk degrades to walk status unavailable.
	shots  *walkdoors.ShotService
	walker *walk.Client
	// grants is the AlphaFlux grant-source seam (TODO T-B.26).
	// In this step it runs in shadow mode only (grant_shadow.go):
	// the local privileged rule still decides access and the
	// seam's answers are compared against it on the diag
	// channel. Nil in direct test constructions, and an
	// unconfigured checker reports Configured false; both mean
	// the local rule decides alone.
	grants grants.Checker
	// ghapp is the server's GitHub App identity (TODO T-H.12):
	// it mints installation tokens for private repo fetches.
	// Nil when the app is not configured in the server env, in
	// which case repo fetches behave exactly as they did before
	// the app existed (per-user token, then anonymous).
	ghapp *ghapp.Minter
	// ghinstall is the multi-tenant installation registry
	// (TODO T-H.12): which GitHub App installations belong to
	// which workbench account. Repo fetches resolve only
	// against the calling account's active records. Always
	// constructed (empty is a valid state); persistence is
	// attached in buildServer when the database is configured.
	ghinstall *ghinstall.Store
	// resultsGhapp is the SECOND GitHub App identity (TODO
	// T-H.14): the write app for results filing, separate from
	// ghapp in credentials, in registry kind, and in purpose.
	// Its tokens are minted only for results filing and never
	// touch a code repo; the read app's tokens never write.
	// Nil when the results app is not configured, in which
	// case filing quietly skips and results live only in the
	// workbench, exactly as before.
	resultsGhapp *ghapp.Minter
	// learnings is the per-repo, per-owner memory of
	// corrections (TODO T-H.22 wave 3): the owner's accepted
	// and rejected findings and standing notes for a repo,
	// read into every later panel brief for that repo.
	// Always constructed (empty is a valid state);
	// persistence is attached in buildServer when the
	// database is configured. Nil in direct test
	// constructions, where brief injection simply has
	// nothing to add.
	learnings *learnings.Store
	// prpending is the pending pull request review registry
	// (TODO T-H.22 wave 5a): signed webhook deliveries for
	// connected repos land here as pending records for the
	// diff run engine. Always constructed (empty is a valid
	// state); persistence is attached in buildServer when
	// the database is configured.
	prpending *prpending.Store
	// pendingSrc is the review queue's read seam over the
	// pending registry (TODO T-H.23). Nil in normal wiring,
	// where queuePendingSource resolves the prpending
	// adapter; tests install a fake here.
	pendingSrc queuedoors.PendingSource
	// queueSeen is the review queue's seen stamp registry
	// (TODO T-H.23): which queue cards the owner has marked
	// seen, and which run they were looking at. Always
	// constructed (empty is a valid state); persistence is
	// attached in buildServer when the database is
	// configured. Nil in direct test constructions, where
	// seen reads answer empty and the seen endpoint refuses
	// plainly.
	queueSeen *queue.SeenStore
	// surveyCache is the repo survey store (TODO T-H.22):
	// per-commit inventories and relation maps plus the
	// per-repo clean baseline index. Nil in normal wiring,
	// where surveyBackend resolves the boot record store (or
	// the in-memory fallback); tests set it to isolate the
	// cache against a fake record store.
	surveyCache *surveysvc.SurveyStore
}

// authenticateUser resolves a request to a site account. Proofs, in
// order: an API key (ccw_ prefix, bearer or x-api-key header), or a
// session token from /api/login. Unapproved accounts are refused on
// every path, matching the login rule (fail closed).
func (a *app) authenticateUser(r *http.Request) (auth.User, error) {
	token := webapi.CredentialFromRequest(r)
	if token == "" {
		return auth.User{}, errors.New("no credential")
	}
	var user auth.User
	var err error
	if strings.HasPrefix(token, "ccw_") {
		user, _, err = a.auth.AuthenticateAPIKey(token)
	} else {
		_, user, err = a.auth.ValidateSession(token)
	}
	if err != nil {
		return auth.User{}, err
	}
	if !user.Approved {
		return auth.User{}, errors.New("account not approved")
	}
	return user, nil
}

// Authenticate implements mcp.Authenticator.
func (a *app) Authenticate(r *http.Request) (mcp.Principal, error) {
	user, err := a.authenticateUser(r)
	if err != nil {
		a.log.Refuse("mcp", "auth_refused", "agent authentication refused", "error", err.Error())
		return mcp.Principal{}, err
	}
	return mcp.Principal{
		UserID: user.ID,
		Owner:  string(user.Owner),
		Email:  user.Email,
		Role:   string(user.Role),
	}, nil
}

// attachUserData wires the activity log and website
// registry to the database through the persistence module.
func attachUserData(cfg config.Config, log *diag.Logger) {
	p := persist.BuildUserDataPersister(cfg, log)
	if p == nil {
		return
	}
	acctdoors.AttachUserDataPersistence(p, log)
}
