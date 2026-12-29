package acctdoors

// One-tap sign-in links (David's order, 2026-11-01: the code
// email's button "does not take you to automatic sign in with
// code", so the button becomes a real sign-in).
//
// GET /auth/link?token=... redeems the single-use link token a
// login code email carried (see auth.IssueLinkCode: 256 bits of
// entropy, SHA-256 at rest, bound to the account and the
// sign-in request, 10 minute expiry, single use, and retired
// the moment the paired 6 digit code is used instead). A valid
// click mints the same session every other door mints and
// lands the person inside the app; anything else (unknown,
// expired, already used, superseded, or over the per-IP budget)
// lands on a plain page saying the link did not work and
// pointing at code sign-in. The two answers never reveal which
// failure happened.
//
// The app keeps its session in localStorage and reads the URL
// fragment for routing, and an HTTP redirect cannot set either;
// so the success answer is a small bridge page: it stores the
// session in exactly the keys the app's TokenStore reads, then
// replaces the location with the app. The page and the refusal
// page are both served no-store: a session bearer must never
// sit in a browser or proxy cache.

import (
	"encoding/json"
	"html/template"
	"net/http"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/limit"
)

// Link redemption budgets, shaped exactly like the code
// budgets: generous for a person tapping a button or two,
// useless for token guessing (which the 256 bit token already
// makes hopeless; the budget also keeps probes visible on the
// diag channel). Overrides: CRITIC_LINK_MAX_ATTEMPTS,
// CRITIC_LINK_WINDOW_SEC.
const (
	defaultLinkMaxAttempts = 30
	defaultLinkWindowSec   = 600
)

var linkLimits = limit.NewBudgetLimiter(
	limit.EnvIntOr("CRITIC_LINK_MAX_ATTEMPTS", defaultLinkMaxAttempts),
	time.Duration(limit.EnvIntOr("CRITIC_LINK_WINDOW_SEC", defaultLinkWindowSec))*time.Second,
	defaultLinkMaxAttempts, defaultLinkWindowSec*time.Second,
)

func (s *Service) HandleAuthLink(w http.ResponseWriter, r *http.Request) {
	w.Header().Set("Cache-Control", "no-store")
	// The refusal page states the live code lifetime, read
	// from the store that enforces it, so the words and the
	// enforcement are the same value.
	expiry := auth.ExpiryPhrase(s.host.Auth().CodeTTL())
	if !linkLimits.Allow(limit.LoginClientIP(r)) {
		s.host.Log().Refuse("auth", "link_rate_limited", "sign-in link refused: redemption budget reached for this client", "ip", limit.LoginClientIP(r))
		writeLinkRefused(w, expiry)
		return
	}
	token := r.URL.Query().Get("token")
	email, purpose, err := s.host.Auth().ConsumeLink(token)
	if err != nil || purpose != auth.CodePurposeLogin {
		s.host.Log().Refuse("auth", "link_refused", "sign-in link did not redeem", "reason", linkRefusalReason(err, purpose))
		writeLinkRefused(w, expiry)
		return
	}
	user, err := s.host.Auth().GetUserByEmail(email)
	if err != nil || !user.Approved {
		s.host.Log().Refuse("auth", "link_refused", "sign-in link redeemed for an account that cannot sign in", "email", email)
		writeLinkRefused(w, expiry)
		return
	}
	sess, err := s.host.Auth().CreateSession(user.ID, s.host.Config().SessionTTL())
	if err != nil {
		s.host.Log().Refuse("auth", "link_session_failed", "sign-in link session could not be created", "error", err.Error())
		writeLinkRefused(w, expiry)
		return
	}
	s.host.Log().Info("auth", "link_signin", "signed in through the email link", "user_id", user.ID, "owner", string(user.Owner))
	writeLinkBridge(w, sess, user, expiry)
}

// linkRefusalReason names the refusal for the diag log only;
// the page the person sees never carries it.
func linkRefusalReason(err error, purpose string) string {
	if err != nil {
		return "invalid_or_expired"
	}
	return "wrong_purpose_" + purpose
}

// linkSessionPayload is the bridge page's one data item: the
// session fields the app's TokenStore rehydrates from
// localStorage, in the same shape writeSession returns to the
// API client. encoding/json escapes <, >, and & in strings, so
// embedding the marshalled payload in the script is safe.
type linkSessionPayload struct {
	Token     string `json:"token"`
	ExpiresAt string `json:"expires_at"`
	UserID    string `json:"user_id"`
	Owner     string `json:"owner"`
	Email     string `json:"email"`
	Role      string `json:"role"`
}

var linkBridgePage = template.Must(template.New("linkbridge").Parse(`<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Signing you in - Critic Workbench</title>
</head>
<body style="margin:0;background:#1B1035;color:#F3EFFF;font-family:Arial,Helvetica,sans-serif;">
<div style="max-width:420px;margin:18vh auto 0;padding:0 20px;text-align:center;">
<p style="font-size:20px;font-weight:bold;">Signing you in...</p>
<p style="color:#C2B5EA;font-size:14px;">One moment while the workbench opens.</p>
</div>
<script>
(function () {
  var s = {{.}};
  try {
    localStorage.setItem('ccw.session.token', s.token);
    localStorage.setItem('ccw.session.user_id', s.user_id);
    localStorage.setItem('ccw.session.owner', s.owner);
    localStorage.setItem('ccw.session.email', s.email);
    localStorage.setItem('ccw.session.role', s.role);
    localStorage.setItem('ccw.session.expires_at', s.expires_at);
  } catch (e) { /* storage unavailable: the app will ask for a code */ }
  location.replace('/#/app/dashboard');
})();
</script>
</body>
</html>
`))

func writeLinkBridge(w http.ResponseWriter, sess auth.Session, user auth.User, expiry string) {
	payload := linkSessionPayload{
		Token:     sess.Token,
		ExpiresAt: sess.ExpiresAt.UTC().Format(time.RFC3339),
		UserID:    user.ID,
		Owner:     string(user.Owner),
		Email:     user.Email,
		Role:      string(user.Role),
	}
	raw, err := json.Marshal(payload)
	if err != nil {
		writeLinkRefused(w, expiry)
		return
	}
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	_ = linkBridgePage.Execute(w, template.JS(raw))
}

// linkRefusedPage renders the link refusal page. expiry is the
// live code lifetime phrase (auth.ExpiryPhrase of the store's
// CodeTTL), composed by the handler, so the page states the
// lifetime the store enforces instead of a compiled one.
func linkRefusedPage(expiry string) string {
	return `<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>That sign-in link did not work - Critic Workbench</title>
</head>
<body style="margin:0;background:#1B1035;color:#F3EFFF;font-family:Arial,Helvetica,sans-serif;">
<div style="max-width:420px;margin:14vh auto 0;padding:0 20px;text-align:center;">
<p style="font-size:22px;font-weight:bold;">That sign-in link did not work</p>
<p style="color:#C2B5EA;font-size:15px;line-height:1.6;">Sign-in links expire after ` + expiry + ` and each one works only once. If you already tapped it, or asked for a newer code since, this one is retired.</p>
<p style="color:#C2B5EA;font-size:15px;line-height:1.6;">You can still type the 6 digit code from the same email, or ask for a fresh one.</p>
<p style="margin-top:24px;"><a href="/#/login" style="display:inline-block;background:#FF5DA2;color:#1B1035;font-weight:bold;font-size:15px;text-decoration:none;padding:12px 26px;border-radius:999px;">Go to the sign-in page</a></p>
</div>
</body>
</html>
`
}

func writeLinkRefused(w http.ResponseWriter, expiry string) {
	w.Header().Set("Content-Type", "text/html; charset=utf-8")
	_, _ = w.Write([]byte(linkRefusedPage(expiry)))
}
