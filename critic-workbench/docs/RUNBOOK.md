<!--
INSTRUCTIONS FOR THIS FILE (user and AI: read before editing. Keep this header.)
WHAT THIS FILE IS: the operations book: build, run, deploy, verify, where things live. Credential pointers by NAME only, never values.
-->
# RUNBOOK: Cortex Critic Workbench

This is the one runbook. It absorbed the root RUNBOOK.md addenda log in the Lane 8 consolidation (Critic 8, record 71, 2026-12-07); nothing operational from that file was dropped, and where the two disagreed (where the web bundle is built) the newer dated instruction won.

## Build
export PATH="$HOME/goroot/go/bin:$PATH"
./scripts/check.sh
go build ./cmd/workbench

## Run locally
MIMO_API_KEY is read from the environment when present; the server starts without it and panel runs refuse with a diag event until it is set.
go run ./cmd/workbench   (listens on CRITIC_ADDR, default :8098)

## Sign-in codes (email login, no passwords)
People sign in and sign up with a 6 digit email code. Delivery needs SMTP in the environment: CRITIC_SMTP_HOST, CRITIC_SMTP_PORT (default 587; 465 is implicit TLS), CRITIC_SMTP_USER, CRITIC_SMTP_PASS, CRITIC_SMTP_FROM (default the user). With CRITIC_SMTP_HOST empty the server runs the log fallback: codes appear only in the diag log (module auth, event auth_code_logged) and the boot log names the active mailer. Code request budgets: CRITIC_CODE_MAX_ATTEMPTS (default 10 per IP), CRITIC_CODE_WINDOW_SEC (default 600), CRITIC_CODE_RESEND_SEC (default 60 per email). Login code emails also carry a one-tap sign-in button: the link token is single use, expires with the code in 10 minutes, is stored only as a SHA-256 hash, and redeems at GET /auth/link under its own per-IP budget (CRITIC_LINK_MAX_ATTEMPTS default 30, CRITIC_LINK_WINDOW_SEC default 600); using the link or the code retires the other. Signup, setup, and mail-test emails never carry the link. Password login is refused for everyone except CRITIC_PASSWORD_LOGIN_EMAILS (default demo@alphaflux.net, the guarded test-account exception; a set list replaces the default wholesale).
The doors check membership openly (David's rule, 2026-10-31): POST /api/login/code emails a code only when the address has an account, and answers 404 "no account for that email" when it does not, so the app tells the person to sign up first. POST /api/signup/code mirrors it: 409 when the address already has an account (log in instead). A 200 from either door always means a code really was emailed; 429 is the code budget and 502 a delivery failure, never dressed up as sent. (The first contract answered {"sent": true} for every address, enumeration safe and silent; it stranded new users at a door that sent nothing, and David replaced it the same day. A merged one-door build shipped in between and was superseded by this rule within the hour.) The mail path self-checks: a probe runs at boot (diag events mail_probe_ok / mail_probe_failed), and an admin can read the state at GET /api/settings/mail and send a real test code to their own inbox from the dashboard Settings card or POST /api/settings/mail/test.
Proof rule for auth or mail changes: not done until a fresh-account walk on the real domain passes (new address signs up with a code read from a real inbox, then the same address signs in through the login door) AND the boot log shows mail_probe_ok. Server logs alone are not proof; the walk is.

## Deploy
Target: hand-managed Docker Compose on ubuntu-server (tree at /home/server/critic-workbench, compose at deploy/docker-compose.yml), Traefik labels for critic.alphaflux.net, own SurrealDB container. DNS A record critic.alphaflux.net to 107.90.116.157 at Phase 6.

Build prep (companion branch adoption, group 1, 2026-12-09): the production image build consumes the assembled tree, never a bare main checkout. The Go tests live on the lab companion branch; scripts/assemble-gate-tree.sh (run from the main checkout, with CRITIC_COMPANION_DIR pointing at the companion clone) materializes the assembled tree: a worktree of the main head with the companion files copied over it at their repo paths. The assembler prints the pairing it assembled, two lines: `main-head <sha>` and `companion-head <sha>`. Rsync that assembled tree to the server in step 3 below and build from it. The Dockerfile itself refuses a testless build tree by name, so a forgotten overlay fails the image build instead of shipping an untested image.

Recipe, in order (every step load bearing):
1. Build the Flutter web bundle ON THE BUILD VM with the pinned Flutter 3.24.5 (~/workspace/tooling/flutter-3.24.5), never with the server's Flutter: cd flutter-app && flutter build web --no-web-resources-cdn --release. The Roboto TTFs in flutter-app/assets/fonts/ are untracked assets and must be present before this build. The image's Dockerfile copies flutter-app/build/web; it does not build Flutter, so skipping this step ships the previous web build while the Go side updates.
2. Stage the rule engine into the bundle: cd .. && scripts/stage-engine-web.sh. This step is NOT optional since release 1.24.0 (TODO T-I.15): the browser pre-scan tab runs the rule engine in the browser, and Flutter's web build does not copy engine/critic_engine.wasm or engine_host.js into build/web. The script places both and prints the staged wasm's sha256; it must equal the CRITIC_ENGINE_WASM_SHA256 pin in the server deploy/.env. A deploy that skips staging ships a pre-scan tab that can never load its engine, with no server-side error to show for it.
3. rsync the repo to the server tree WITHOUT --delete, always excluding deploy/.env (server only, holds the database credentials; the hard rule in the deploy sync section below), .git, and engine/target.
4. cd deploy && docker compose up -d --build workbench (plain up -d reuses the old image).
5. Verify: /healthz answers ok, the boot log shows persistence_on and bundle_loaded, and the served main.dart.js timestamp inside the container matches the build from step 1.
6. Confirm the walker is alive: docker ps shows deploy-walker-1 up and healthy. If it has exited, run docker compose up -d walker from deploy/ to restart it, then check again.

## Deploy sync rule: deploy/.env is NEVER synced (added 2026-10-29 night, incident)
- deploy/.env exists ONLY on the server. The rsync that ships the repo MUST exclude it: rsync -az --exclude '.git' --exclude 'flutter-app/build' --exclude 'deploy/.env' (the exclusion, not the exact flag list, is the rule; the current recipe above excludes what it excludes and always this file). The wave 2 deploy ran without that exclusion under --delete and deleted the file; it held the generated SurrealDB root credentials, which existed nowhere else, and the original database became unreadable (see STATUS.md, deploy incident). Any future deploy that touches the server tree without this exclusion repeats the loss.
- The database volume is pinned in compose as deploy_critic-data-v2. The original deploy_critic-data volume is stranded and preserved on purpose (DECISIONS 2026-10-29 night); do not delete it without David's word, and do not point compose back at it (its credentials are lost).
- FRESH VOLUME WARNING applies per volume name: for deploy_critic-data-v2 the one-time fix was docker run --rm -v deploy_critic-data-v2:/data alpine chown -R 65532:65532 /data before first start.

## Persistence operations (added 2026-10-29)
- The workbench stores accounts, sessions, API keys, runs, findings, and token logs in its own SurrealDB (namespace critic, database critic, tables ccw_user, ccw_session, ccw_apikey, ccw_run, ccw_finding, ccw_tokenlog) through the REST /key API. Boot log says persistence_on with the restored user count; persistence_off or persistence_unavailable in the log means the stores are in memory only and the next restart loses them.
- The app needs CRITIC_SURREAL_USER and CRITIC_SURREAL_PASS in its environment (the compose file passes them from the deploy .env).
- FRESH VOLUME WARNING: a brand new critic-data volume is root-owned and SurrealDB (image user 65532) cannot create its database, exiting with a RocksDB PermissionDenied. Fix once per fresh volume: docker run --rm -v deploy_critic-data:/data alpine chown -R 65532:65532 /data, then start the stack. This bit the first deploy silently: the database container had never actually run until 2026-10-29, found only when persistence work started using it.

## Deploy health gating (added 2026-10-29 late)
- The SurrealDB service carries a healthcheck that runs the image's own probe, /surreal is-ready against http://127.0.0.1:8000 (the image ships no shell, curl, or wget, so the probe is the binary itself). The workbench service declares depends_on with condition: service_healthy, so the app container does not start until the database answers. Watch for the database reporting Healthy in docker compose ps before judging a workbench boot problem.
- This pairs with the app-side rule: when persistence is configured but hydration fails at boot, /setup stays closed (503, diag refusal setup_refused_degraded) and the boot log says plainly the server is running degraded. A degraded boot is an operator problem to fix at the database, never a reason to re-run setup.

## Database credentials (added 2026-10-29 late)
- SurrealDB takes its root credentials from the SURREAL_USER and SURREAL_PASS environment entries on the database service, interpolated from CRITIC_SURREAL_USER and CRITIC_SURREAL_PASS in deploy/.env. The start command is plain (start file:/data/critic.db): credentials never appear on a command line or in a process list anymore.
- SurrealDB only applies the root user and pass when no root user exists yet, so editing the .env values does NOT rotate credentials on an existing database. Treat a real rotation as a database operation, not a config edit.
- deploy/.env.example lists every variable the compose stack consumes, names only, no values.

## First-run setup (added 2026-10-29 night)
- On a fresh store with zero accounts, /setup answers 200 and the first account created becomes the admin, exactly like the original first run. It closes itself the moment that account exists. Until an admin account exists, nobody can log in and scripts/smoke.sh (on the companion branch, lab, at the same path since adoption group 6; run it from the companion checkout or an assembled tree) reports its /setup line as FAIL (expected 404, got 200); that single failure is the known signature of this state, not a regression.

## Panel timeout and smoke checks (added 2026-10-29 night)
- Panel execution has its own budget: CRITIC_PANEL_TIMEOUT_SEC (default 3600) bounds one whole chunked panel run at both call sites; CRITIC_REQUEST_TIMEOUT_SEC (default 120) still bounds HTTP requests. A corpus-scale gate run taking tens of minutes is normal, not a hang.
- scripts/smoke.sh (companion branch, lab, same path since adoption group 6) is the deploy proof harness: section 1 is the unauthenticated battery (safe any time), section 2 runs only when CCW_API_KEY is set in the environment and proves MCP whoami, panel status, one run, one upload, and one gate submit with a real key. The key is read from the environment only and never echoed.

## API keys minted before the 2026-10-29 late deploy are dead (added 2026-10-29 late)
- Keys persisted before the hash persistence fix reached the database with no hash (the adapter dropped it), so they can never authenticate again and cannot be recovered from ccw_apikey. Anyone holding such a key must mint a fresh one, in the Keys tab or through admin provisioning. Keys minted after the fix persist correctly, proven by a restart round trip test through the real JSON encoding (TestKeyAndPasswordSurviveRestartThroughRealJSON).

## Verify
./scripts/check.sh prints ALL GATES GREEN. After deploy: signed-in walkthrough on the real domain for both accounts (TODO T-6.3).

## Where things live
- Repo: AlphaFlux-llc/cortex-critic-workbench (private; moved from David2024patton/cortex-critic-workbench on 2026-12-07)
- MiMo key: server-side environment variable MIMO_API_KEY, set through secure entry only, never in this repo
- Cortex brain: https://cortex.itak.live, reached through internal/cortexclient

## Gotchas
- The Flutter framework owns the URL through MaterialApp.router (routing/app_router.dart). Do not hand-mirror the location hash: the framework's built-in route handling restores the URL to the last fragment it absorbed whenever the hash changes externally, and a hand-rolled listener cannot reliably win that race (proven live 2026-10-30).
- Dokploy compose redeploys do not pull git; use the compose deploy webhook, then verify the running container changed (house rule, see the Cortex runbook pattern).
- Traefik routing for compose stacks needs labels on the routable service and the dokploy-network; a manual dynamic file alone does nothing.

## GitHub Apps (read app and results app)
Two separate apps, never interchangeable. The read app (AlphaFlux Critic) fetches private code repos: CRITIC_GHAPP_ID + CRITIC_GHAPP_KEY_B64 (base64 PEM) in deploy/.env, webhook secret CRITIC_GHAPP_WEBHOOK_SECRET, boot lines ghapp_ready / ghinstall_persistence_on. The results app (AlphaFlux Critic Results, Contents read and write, installed only on results repos) files finished run reports into each owner's own results repo: CRITIC_RESULTS_GHAPP_ID + CRITIC_RESULTS_GHAPP_KEY_B64 in deploy/.env, passed through deploy/docker-compose.yml, boot line results_ghapp_ready. Both pairs follow the same rule: id and key set together or not at all; a partial set refuses the boot config validation. Keys land in the server env only, by hand, never through chat or git. Accounts connect a results repo with POST /api/github/results-installation {installation_id, repo}; filing then happens on its own when a run finishes (diag module results, events result_filed / result_file_failed / result_file_skipped), one commit per run, INDEX.md at the repo root, folders named <target-slug>/<date>-<run-id>/ holding report.md and findings.md.
