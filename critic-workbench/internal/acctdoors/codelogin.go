package acctdoors

// Email-code sign-in (David's no-passwords rule, 2026-10-30):
// people sign in and sign up with an email address and a 6 digit
// code sent to that address. Passwords are gone from the human
// flows. The code store, its TTL, its attempt cap, and its
// hashing live in internal/auth (codes.go); delivery lives in
// internal/mailer; this file is the HTTP shape:
//
//	POST /api/login/code   {email}        -> 200 {"sent": true} when a
//	                                        code was emailed to an
//	                                        account address; 404 when
//	                                        the address has no account
//	POST /api/login        {email, code}  -> the session JSON
//	POST /api/signup/code  {email}        -> 200 {"sent": true} when a
//	                                        code was emailed; 409 when
//	                                        the address already has an
//	                                        account (sign in instead)
//	POST /api/signup       {email, code, name} -> see signup_api.go
//	POST /api/logout       (session)      -> revokes the caller's
//	                                        session server-side
//
// Membership is checked openly (David's rule, 2026-10-31): the
// doors say whether an address has an account instead of
// pretending a code was sent. The first build answered
// {"sent": true} for every address (enumeration safety) and
// stranded new users at a silent sign-in door that sent nothing;
// David replaced that contract the same day with honesty: check
// first, state the truth, and send codes only where they belong.
// Account existence is therefore discoverable by design here,
// and the code budgets below are the abuse control. Within that
// design, the per-IP budget runs BEFORE the existence check in
// both request doors (security fix, 2026-12-04): a caller inside
// budget gets the honest answer, and a network spraying the
// doors gets the same 429 for every address, real or not, so
// bulk probing learns nothing. A 200 from a
// code door always means a code really was emailed; refusals are
// 404 (no account), 409 (already registered), 429 (budget), and
// 502 (delivery failed, never dressed up as sent).
//
// The one deliberate exception: POST /api/login still accepts
// {email, password} for the addresses on the password-login
// allowlist (CRITIC_PASSWORD_LOGIN_EMAILS, default
// demo@alphaflux.net). That list exists for test accounts only:
// the demo account is a deliberate, guarded fixture whose
// password is published for demos, and automated tests drive
// fixture accounts the same way. It is NOT a human sign-in path:
// any other address presenting a password gets the same generic
// 401 as a bad code, and every password attempt, allowed or not,
// is named on the diag channel (password_login_exception /
// password_login_refused) so the exception can never operate
// quietly.

import (
	"context"
	"encoding/json"
	"net/http"
	"os"
	"strings"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/limit"
	"criticworkbench/internal/mailer"
	"criticworkbench/internal/webapi"
)

// defaultPasswordLoginEmails is the CRITIC_PASSWORD_LOGIN_EMAILS
// default: the demo test account, and nothing else.
const defaultPasswordLoginEmails = "demo@alphaflux.net"

// passwordLoginEmails parses CRITIC_PASSWORD_LOGIN_EMAILS (comma
// separated) over the default, normalised like the auth store
// normalises addresses. It is read per call, like
// privilegedEmails, so the environment is the live source.
func passwordLoginEmails() map[string]bool {
	raw := strings.TrimSpace(os.Getenv("CRITIC_PASSWORD_LOGIN_EMAILS"))
	if raw == "" {
		raw = defaultPasswordLoginEmails
	}
	out := map[string]bool{}
	for _, part := range strings.Split(raw, ",") {
		if e := normaliseEmailForProfile(part); e != "" {
			out[e] = true
		}
	}
	return out
}

// PasswordLoginAllowed reports whether email is on the
// test-account password exception list.
func PasswordLoginAllowed(email string) bool {
	return passwordLoginEmails()[normaliseEmailForProfile(email)]
}

// Code request budgets: sending mail is the scarce resource, so
// code requests get their own limiter pair on top of the login
// budget. Per client IP the shape mirrors the setup budget; per
// email the cap is one live request per resend window, so a
// second request inside the window is a silent no-op even from a
// fresh IP. Overrides: CRITIC_CODE_MAX_ATTEMPTS,
// CRITIC_CODE_WINDOW_SEC, CRITIC_CODE_RESEND_SEC.
const (
	defaultCodeMaxAttempts = 10
	defaultCodeWindowSec   = 600
	defaultCodeResendSec   = 60
)

type codeLimiters struct {
	ip    *limit.Limiter
	email *limit.Limiter
}

func codeLimitersFromEnv() *codeLimiters {
	max := limit.EnvIntOr("CRITIC_CODE_MAX_ATTEMPTS", defaultCodeMaxAttempts)
	winSec := limit.EnvIntOr("CRITIC_CODE_WINDOW_SEC", defaultCodeWindowSec)
	resendSec := limit.EnvIntOr("CRITIC_CODE_RESEND_SEC", defaultCodeResendSec)
	return &codeLimiters{
		ip:    limit.NewBudgetLimiter(max, time.Duration(winSec)*time.Second, defaultCodeMaxAttempts, defaultCodeWindowSec*time.Second),
		email: limit.NewBudgetLimiter(1, time.Duration(resendSec)*time.Second, 1, defaultCodeResendSec*time.Second),
	}
}

// codeLimits is the live budget pair for both code request
// endpoints.
var codeLimits = codeLimitersFromEnv()

// resetCodeLimitersForTest swaps in generous budgets so code flow
// tests sharing one client IP do not throttle each other.
func ResetCodeLimitersForTest() {
	codeLimits = &codeLimiters{
		ip:    limit.NewBudgetLimiter(1000, time.Minute, 1000, time.Minute),
		email: limit.NewBudgetLimiter(1000, time.Minute, 1000, time.Minute),
	}
}

// codeMailer returns the app's configured mailer, building the
// log fallback when the app was wired without one (direct test
// constructions), so a code request never panics on a nil seam.
// The fallback carries the app's own code-logging posture
// (Lane 6 item 10): a test construction that means to read
// codes from the log opts in through its config, exactly as
// production does.
func (s *Service) codeMailer() mailer.Mailer {
	if s.host.Mailer() != nil {
		return s.host.Mailer()
	}
	m, _ := mailer.New(mailer.Config{AllowLogCodes: s.host.Config().AllowLogCodes, CodeTTL: s.host.Config().SignInCodeTTL()}, s.host.Log())
	return m
}

// issueAndSendCode mints a code for email under purpose and hands
// it to the mailer. A delivery failure is logged by the mailer and
// reported here as false; the code request endpoints surface it
// as their 502 refusal, never as a sent state.
//
// The LOGIN purpose mints the one-tap link alongside the code
// (IssueLinkCode): the email's button signs the person in with
// the link's own single-use token, and typing the code instead
// retires the link, exactly as using the link retires the code.
// Signup, setup, and the mail self-test mint code-only requests:
// a signup click cannot supply the account's name, a setup click
// must not shortcut the first-run ceremony, and a test code can
// never sign anyone in.
func (s *Service) issueAndSendCode(ctx context.Context, email, purpose string) bool {
	if purpose == auth.CodePurposeLogin {
		code, token, err := s.host.Auth().IssueLinkCode(email, purpose)
		if err != nil {
			if s.host.Log() != nil {
				s.host.Log().Refuse("auth", "code_issue_failed", "sign-in code could not be generated", "error", err.Error())
			}
			return false
		}
		link := "https://" + s.host.Config().Domain + "/auth/link?token=" + token
		if err := s.codeMailer().SendCode(ctx, email, code, link); err != nil {
			return false
		}
		return true
	}
	code, err := s.host.Auth().IssueCode(email, purpose)
	if err != nil {
		if s.host.Log() != nil {
			s.host.Log().Refuse("auth", "code_issue_failed", "sign-in code could not be generated", "error", err.Error())
		}
		return false
	}
	if err := s.codeMailer().SendCode(ctx, email, code, ""); err != nil {
		return false
	}
	return true
}

// codeIPAllowed applies the caller's per-network code budget.
// Both request-code doors run it BEFORE the account-existence
// check (security fix, 2026-12-04): a network spraying requests
// gets the same 429 for every address, so the doors cannot be
// used to probe which emails hold accounts. Over budget is
// answered 429 by the endpoints and named on the diag channel.
func (s *Service) codeIPAllowed(r *http.Request) bool {
	if !codeLimits.ip.Allow(limit.LoginClientIP(r)) {
		if s.host.Log() != nil {
			s.host.Log().Refuse("auth", "code_request_rate_limited", "code request refused: rate limit reached for this client", "ip", limit.LoginClientIP(r))
		}
		return false
	}
	return true
}

// codeEmailAllowed applies the per-address resend budget. It
// runs after the existence check in both doors: the resend
// answer is only owed to addresses the door already answered
// for, and either budget spent refuses with the same plain 429.
func (s *Service) codeEmailAllowed(email string) bool {
	if !codeLimits.email.Allow("email:" + normaliseEmailForProfile(email)) {
		if s.host.Log() != nil {
			s.host.Log().Refuse("auth", "code_request_resend_window", "code request inside the resend window; no new code sent", "email", normaliseEmailForProfile(email))
		}
		return false
	}
	return true
}

// looksLikeEmail is the signup-door shape check: the same rule
// the auth store applies at account creation (text, an @ with
// something on both sides, a dot in the domain part). The store
// still validates for real when the account is created.
func looksLikeEmail(email string) bool {
	if email == "" || strings.ContainsAny(email, " \t\r\n") {
		return false
	}
	at := strings.LastIndex(email, "@")
	return at > 0 && at < len(email)-1 && strings.Contains(email[at+1:], ".")
}

// decodeCodeRequest reads a {email} body leniently: a malformed
// body yields an empty email, which the handlers then answer
// with their no-account / invalid-address refusal.
func decodeCodeRequest(w http.ResponseWriter, r *http.Request) string {
	var body struct {
		Email string `json:"email"`
	}
	_ = json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body)
	return normaliseEmailForProfile(body.Email)
}

// handleLoginCode answers POST /api/login/code under David's
// membership rule (see the file header): the address is checked
// first. No account (or an unapproved one, which cannot sign in)
// is a plain 404 saying so, and nothing is stored or sent. An
// account address over budget is a 429, a delivery failure a
// 502, and only a code that really went out earns the 200.
func (s *Service) HandleLoginCode(w http.ResponseWriter, r *http.Request) {
	email := decodeCodeRequest(w, r)
	if !s.codeIPAllowed(r) {
		webapi.WriteAPIErrorFields(w, http.StatusTooManyRequests, "", "too many code requests; wait a few minutes and try again", map[string]any{"sent": false})
		return
	}
	user, err := s.host.Auth().GetUserByEmail(email)
	if email == "" || err != nil || !user.Approved {
		webapi.WriteAPIErrorFields(w, http.StatusNotFound, "", "no account for that email", map[string]any{"sent": false})
		return
	}
	if !s.codeEmailAllowed(email) {
		webapi.WriteAPIErrorFields(w, http.StatusTooManyRequests, "", "too many code requests; wait a few minutes and try again", map[string]any{"sent": false})
		return
	}
	if !s.issueAndSendCode(r.Context(), email, auth.CodePurposeLogin) {
		webapi.WriteAPIErrorFields(w, http.StatusBadGateway, "", "the code could not be sent", map[string]any{"sent": false})
		return
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"sent": true})
}

// handleSignupCode answers POST /api/signup/code under the same
// rule, mirrored: an address that already has an account is a
// plain 409 saying so (sign in instead), and nothing is sent. A
// new, well-formed address gets its code and the 200.
func (s *Service) HandleSignupCode(w http.ResponseWriter, r *http.Request) {
	email := decodeCodeRequest(w, r)
	if !s.codeIPAllowed(r) {
		webapi.WriteAPIErrorFields(w, http.StatusTooManyRequests, "", "too many code requests; wait a few minutes and try again", map[string]any{"sent": false})
		return
	}
	if !looksLikeEmail(email) {
		webapi.WriteAPIErrorFields(w, http.StatusBadRequest, "", "enter a valid email address", map[string]any{"sent": false})
		return
	}
	if _, err := s.host.Auth().GetUserByEmail(email); err == nil {
		webapi.WriteAPIErrorFields(w, http.StatusConflict, "", "that email already has an account", map[string]any{"sent": false})
		return
	}
	if !s.codeEmailAllowed(email) {
		webapi.WriteAPIErrorFields(w, http.StatusTooManyRequests, "", "too many code requests; wait a few minutes and try again", map[string]any{"sent": false})
		return
	}
	if !s.issueAndSendCode(r.Context(), email, auth.CodePurposeSignup) {
		webapi.WriteAPIErrorFields(w, http.StatusBadGateway, "", "the code could not be sent", map[string]any{"sent": false})
		return
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"sent": true})
}

// writeSession mints a session for user and writes the one
// session response shape every sign-in path returns (login by
// code, the password exception, and signup): token, expires_at,
// and the user summary. Signup adds its profile field on top.
func (s *Service) writeSession(w http.ResponseWriter, status int, user auth.User, extra map[string]any) {
	sess, err := s.host.Auth().CreateSession(user.ID, s.host.Config().SessionTTL())
	if err != nil {
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "session failed")
		return
	}
	payload := map[string]any{
		"token":      sess.Token,
		"expires_at": sess.ExpiresAt,
		"user": map[string]any{
			"id": user.ID, "owner": string(user.Owner),
			"email": user.Email, "role": string(user.Role),
		},
	}
	for k, v := range extra {
		payload[k] = v
	}
	webapi.WriteJSON(w, status, payload)
}

// handleLogout answers POST /api/logout (security fix,
// 2026-12-04): the caller's session is revoked server-side
// through the auth store's RevokeSession, so signing out ends
// the session everywhere, not just in this browser's storage.
// Before this door existed, logout only cleared the client and
// a copied token kept working until it expired. An API key is
// not a session and is refused here (keys are revoked through
// the keys surface); no credential, a bad one, or an expired
// session is the same plain 401. The setup flow's cookie is
// cleared alongside, so a browser signed in through /setup is
// signed out everywhere too. Every refusal names its reason on
// the diag channel (security gate round, 2026-12-04): the
// caller still gets the one plain 401, but a silent door is
// how a broken sign-out hides.
func (s *Service) HandleLogout(w http.ResponseWriter, r *http.Request) {
	cred := webapi.CredentialFromRequest(r)
	if cred == "" || strings.HasPrefix(cred, "ccw_") {
		if s.host.Log() != nil {
			reason := "no credential presented"
			if cred != "" {
				reason = "an API key is not a session; keys are revoked through the keys surface"
			}
			s.host.Log().Refuse("auth", "logout_refused", "logout refused", "reason", reason)
		}
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	_, user, err := s.host.Auth().ValidateSession(cred)
	if err != nil {
		if s.host.Log() != nil {
			s.host.Log().Refuse("auth", "logout_refused", "logout refused: the session did not validate", "reason", err.Error())
		}
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "unauthorized")
		return
	}
	s.host.Auth().RevokeSession(cred)
	http.SetCookie(w, &http.Cookie{
		Name: "ccw_session", Value: "", Path: "/",
		HttpOnly: true, MaxAge: -1,
	})
	if s.host.Log() != nil {
		s.host.Log().Verdict("auth", "logout", "session revoked at logout", "user_id", user.ID)
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{"ok": true})
}

// SetCodeLimitersForTest swaps the live code budget pair for
// a test's own budgets (the reset seam's companion: tests
// that need a spent budget install it here and restore with
// ResetCodeLimitersForTest).
func SetCodeLimitersForTest(ip, email *limit.Limiter) {
	codeLimits = &codeLimiters{ip: ip, email: email}
}
