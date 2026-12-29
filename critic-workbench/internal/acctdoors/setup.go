package acctdoors

import (
	"html"
	"net/http"
	"strings"
	"sync"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/persist"
	"criticworkbench/internal/webapi"
)

// First-run setup (part of TODO T-1.3): while the site has zero
// accounts, /setup lets the first visitor create the david admin
// account. The flow is the email-code shape every sign-in on this
// site uses (David's no-passwords rule, 2026-10-30): enter an
// email, receive a 6 digit code, enter the code, and the account
// exists and this browser is signed in. No password is chosen,
// asked for, or passed through chat, a config file in this repo,
// or an operator. The moment one account exists, /setup closes
// for good. It also stays closed whenever a configured workbench
// database failed to hydrate at boot: a zero count then means the
// accounts did not load, not that none exist (finding 1).

const setupStyle = `<style>
body{font-family:system-ui,sans-serif;margin:0;background:#0c0f14;color:#e8ecf1}
main{max-width:30rem;margin:0 auto;padding:2rem 1rem}
h1{font-size:1.4rem}
p{color:#9fb0c3;line-height:1.5}
label{display:block;margin:1rem 0 .3rem;font-size:.95rem}
input{width:100%;min-height:44px;font-size:16px;padding:.5rem;border-radius:.5rem;border:1px solid #2a3444;background:#12161d;color:#e8ecf1;box-sizing:border-box}
button{margin-top:1.2rem;min-height:44px;width:100%;font-size:1rem;border:0;border-radius:.5rem;background:#2f6fed;color:#fff;cursor:pointer}
.err{color:#ff9c9c}
code{background:#12161d;padding:.1rem .35rem;border-radius:.3rem}
</style>`

const setupPage = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Set up Cortex Critic Workbench</title>
` + setupStyle + `
</head>
<body>
<main>
<h1>Set up Cortex Critic Workbench</h1>
<p>This site has no accounts yet. Create the admin account now, in two steps: enter the email you want to administer with, and we send it a 6 digit sign-in code; enter the code on the next screen and the account is created. This site signs in with email codes, so there is no password to choose or remember. This page closes permanently once the account exists.</p>
<form method="post" action="/setup">
<label for="email">Admin email</label>
<input id="email" name="email" type="email" autocomplete="email" required>
<button type="submit">Email me a sign-in code</button>
</form>
</main>
</body>
</html>`

// setupCodePage renders step 2: the code form for the address a
// code was just sent to, with an optional error line after a
// refused attempt. expiry is the live code lifetime phrase
// (auth.ExpiryPhrase of the store's CodeTTL), composed by the
// caller, so the page states the lifetime the store enforces.
func setupCodePage(email, errLine, expiry string) string {
	errHTML := ""
	if errLine != "" {
		errHTML = `<p class="err">` + html.EscapeString(errLine) + `</p>`
	}
	return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Enter your sign-in code</title>
` + setupStyle + `
</head>
<body>
<main>
<h1>Enter your sign-in code</h1>
<p>We sent a 6 digit code to <strong>` + html.EscapeString(email) + `</strong>. Enter it here within ` + expiry + ` to create the admin account. If this server has no mail configured, the code is in the server log instead.</p>
` + errHTML + `
<form method="post" action="/setup">
<input type="hidden" name="email" value="` + html.EscapeString(email) + `">
<label for="code">Sign-in code</label>
<input id="code" name="code" type="text" inputmode="numeric" autocomplete="one-time-code" required>
<button type="submit">Create admin account</button>
</form>
</main>
</body>
</html>`
}

const setupDonePage = `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Admin account created</title>
<style>
body{font-family:system-ui,sans-serif;margin:0;background:#0c0f14;color:#e8ecf1}
main{max-width:30rem;margin:0 auto;padding:2rem 1rem}
p{color:#9fb0c3;line-height:1.5}
code{background:#12161d;padding:.1rem .35rem;border-radius:.3rem}
</style>
</head>
<body>
<main>
<h1>Admin account created</h1>
<p>Your admin account is ready and this browser is signed in. Continue to the workbench:</p>
<p><a href="/" style="display:block;text-align:center;margin-top:1.2rem;min-height:44px;line-height:44px;font-size:1rem;border-radius:.5rem;background:#2f6fed;color:#fff;text-decoration:none">Continue to the workbench</a></p>
<p>People sign in with an email code; there are no passwords on this site. Agents reach this site at <code>https://critic.alphaflux.net/mcp</code> with an API key you mint in the Keys tab; hand keys to agents through a secure channel, never in chat.</p>
<p>The setup page is now closed.</p>
</main>
</body>
</html>`

// setupMu serializes the zero-account check and the first
// account creation in handleSetupPost. Without it, two concurrent
// POSTs in the zero-account window could both pass the check and
// both become admins (audit 2026-10-29, finding 7).
var setupMu sync.Mutex

// setupDegraded refuses the request when the workbench database
// is configured but hydration failed at boot. In that state the
// zero user count means "accounts did not load", not "first run",
// so setup must stay closed: the first visitor would otherwise
// become admin and be written through to the real database
// (audit 2026-10-29, finding 1). Fail closed, with a diag refusal.
func (s *Service) setupDegraded(w http.ResponseWriter) bool {
	if !persist.PersistenceDegraded() {
		return false
	}
	s.host.Log().Refuse("setup", "setup_refused_degraded", "setup refused: workbench database is configured but hydration failed at boot; setup stays closed until a healthy restart")
	http.Error(w, "setup is unavailable: the workbench database did not load at boot; fix the database connection and restart the server", http.StatusServiceUnavailable)
	return true
}

func (s *Service) HandleSetupStatus(w http.ResponseWriter, r *http.Request) {
	degraded := persist.PersistenceDegraded()
	open := !degraded && s.host.Auth().UserCount() == 0
	s.host.Log().Info("setup", "setup_status_checked", "checked first-run setup availability", "open", open, "degraded", degraded)
	webapi.WriteJSON(w, http.StatusOK, map[string]bool{"open": open})
}

func (s *Service) HandleSetupGet(w http.ResponseWriter, r *http.Request) {
	if s.setupDegraded(w) {
		return
	}
	if s.host.Auth().UserCount() > 0 {
		http.NotFound(w, r)
		return
	}
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	_, _ = w.Write([]byte(setupPage))
}

// handleSetupPost runs both steps of the flow. A POST carrying
// only an email is step 1 (send the code, render the code form);
// a POST carrying a code is step 2 (verify it, create the admin,
// set the session cookie). The zero-account gate is checked on
// both steps, and step 2 holds setupMu across the count check
// and the creation so the pair stays atomic (finding 7).
func (s *Service) HandleSetupPost(w http.ResponseWriter, r *http.Request) {
	if s.setupDegraded(w) {
		return
	}
	if err := r.ParseForm(); err != nil {
		http.Error(w, "bad form", http.StatusBadRequest)
		return
	}
	email := normaliseEmailForProfile(r.FormValue("email"))
	code := strings.TrimSpace(r.FormValue("code"))
	if code == "" {
		s.setupSendCode(w, r, email)
		return
	}
	s.setupCreateAdmin(w, email, code)
}

// setupSendCode is step 1: gate, issue, deliver, render step 2.
func (s *Service) setupSendCode(w http.ResponseWriter, r *http.Request, email string) {
	if s.host.Auth().UserCount() > 0 {
		s.host.Log().Refuse("setup", "setup_closed", "setup attempted after first account exists")
		http.Error(w, "setup is closed", http.StatusForbidden)
		return
	}
	if !looksLikeEmail(email) {
		http.Error(w, "check the email address", http.StatusBadRequest)
		return
	}
	s.issueAndSendCode(r.Context(), email, auth.CodePurposeSetup)
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	_, _ = w.Write([]byte(setupCodePage(email, "", auth.ExpiryPhrase(s.host.Auth().CodeTTL()))))
}

// setupCreateAdmin is step 2: verify the code under the lock,
// create the david admin, and sign this browser in.
func (s *Service) setupCreateAdmin(w http.ResponseWriter, email, code string) {
	// The count check and the creation stay under one lock so the
	// pair is atomic against concurrent setup POSTs (finding 7).
	setupMu.Lock()
	defer setupMu.Unlock()
	if s.host.Auth().UserCount() > 0 {
		s.host.Log().Refuse("setup", "setup_closed", "setup attempted after first account exists")
		http.Error(w, "setup is closed", http.StatusForbidden)
		return
	}
	if err := s.host.Auth().VerifyCode(email, auth.CodePurposeSetup, code); err != nil {
		s.host.Log().Refuse("setup", "setup_code_refused", "setup refused: bad or expired code")
		w.Header().Set("Content-Type", "text/html; charset=utf-8")
		w.WriteHeader(http.StatusUnauthorized)
		expiry := auth.ExpiryPhrase(s.host.Auth().CodeTTL())
		_, _ = w.Write([]byte(setupCodePage(email, "That code did not check out. Codes expire in "+expiry+" and burn after 5 wrong tries; go back and request a fresh one if needed.", expiry)))
		return
	}
	password, err := randomPassword()
	if err != nil {
		http.Error(w, "random source failed", http.StatusInternalServerError)
		return
	}
	user, err := s.host.Auth().CreateUserProvisioned(auth.OwnerDavid, email, auth.RoleAdmin, password)
	if err != nil {
		s.host.Log().Refuse("setup", "setup_create_failed", "first account not created", "error", err.Error())
		http.Error(w, "could not create the account: check the email", http.StatusBadRequest)
		return
	}
	if err := s.host.Auth().SetApproved(user.ID, true); err != nil {
		http.Error(w, "approval failed", http.StatusInternalServerError)
		return
	}
	sess, err := s.host.Auth().CreateSession(user.ID, s.host.Config().SessionTTL())
	if err != nil {
		http.Error(w, "session failed", http.StatusInternalServerError)
		return
	}
	http.SetCookie(w, &http.Cookie{
		Name:     "ccw_session",
		Value:    sess.Token,
		Path:     "/",
		HttpOnly: true,
		Secure:   true,
		SameSite: http.SameSiteLaxMode,
		Expires:  sess.ExpiresAt,
	})
	s.host.Log().Verdict("setup", "admin_created", "first admin account created via setup", "owner", string(user.Owner), "user", user.ID)
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	_, _ = w.Write([]byte(setupDonePage))
}
