package acctdoors

// Public signup: POST /api/signup/code emails a 6 digit code and
// POST /api/signup {email, code, name} completes registration
// (David's no-passwords rule, 2026-10-30: no password anywhere in
// the flow). David's rule for accounts: anyone may sign up and
// use the workbench, but accounts other than the privileged two
// are members with a website limit (profile_api.go carries the
// limit and the usage seam); privileged accounts are owners with
// no limit, and the david@itak.live account is also the admin.
//
// The doors check membership openly (David's rule, 2026-10-31,
// see codelogin.go): the signup code door refuses an address
// that already has an account with a 409, and the sign-in door
// is where existing addresses get their codes. This submit
// handler still answers an existing address with the login
// session shape (200) when a valid signup-purpose code is
// presented, as a backstop for a code issued just before the
// account came to exist; the doors never disagree about who
// someone is.
//
// Accounts are created through the existing auth store, the same
// path admin provisioning uses (CreateUser with a random
// unclaimed password, since the store requires one and no human
// will ever present it, then SetApproved so the account can sign
// in immediately: signup here is open, not gated). The response
// is the POST /api/login success shape, plus the new Profile, so
// a fresh signup lands signed in.
//
// Owner safety rule (security fix, 2026-12-04): an account's
// auth owner is its data scope, so it is never derived raw from
// an uncontrolled string. The two privileged addresses claim
// their reserved scopes through the operator path
// (CreateUserProvisioned) after proving control of the address
// by code. Everyone else gets a member scope: the slugified
// local part, prefixed when it would name a reserved scope, and
// uniquified by the auth store when another account already
// holds it. There is no fallback into an existing scope: a
// creation error fails the signup plainly.

import (
	"crypto/sha256"
	"encoding/json"
	"fmt"
	"net/http"
	"os"
	"strings"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/limit"
	"criticworkbench/internal/webapi"
)

// CandyPalette is the hub color rotation for contributors: the
// candy scheme of the liquid brain (concept 51) plus its
// supporting hues. It is declared here and shared: signup assigns
// from it by email hash, and the people directory (people_api.go)
// falls back to it by user id hash for accounts with no profile.
var CandyPalette = []string{
	"#29D3EE", "#FF5DA2", "#FFD23F", "#7BE495",
	"#B18CFF", "#FF9F68", "#4DD0C4", "#FF7A93",
}

// colorForEmail picks a palette color deterministically from the
// email, so the same address always gets the same candy color.
func colorForEmail(email string) string {
	sum := sha256.Sum256([]byte(normaliseEmailForProfile(email)))
	return CandyPalette[int(sum[0])%len(CandyPalette)]
}

const (
	// defaultPrivilegedEmails is the CRITIC_PRIVILEGED_EMAILS
	// default: the two owner accounts of the demo rule.
	defaultPrivilegedEmails = "david@itak.live,chris.tcr.2012@gmail.com"
	// signupAdminEmail is the one privileged address that also
	// receives the admin role at signup.
	signupAdminEmail = "david@itak.live"

	defaultSignupMaxAttempts = 5
	defaultSignupWindowSec   = 600
)

// privilegedEmails parses CRITIC_PRIVILEGED_EMAILS (comma
// separated) over the default pair, normalised like the auth
// store normalises addresses.
func privilegedEmails() map[string]bool {
	raw := strings.TrimSpace(os.Getenv("CRITIC_PRIVILEGED_EMAILS"))
	if raw == "" {
		raw = defaultPrivilegedEmails
	}
	out := map[string]bool{}
	for _, part := range strings.Split(raw, ",") {
		if e := normaliseEmailForProfile(part); e != "" {
			out[e] = true
		}
	}
	return out
}

// forcedSlug pins the two original contributors to the slugs the
// brain map already knows them by, regardless of what slugify
// would make of their addresses. Everyone else derives a slug
// from their email local part.
func forcedSlug(email string) string {
	switch normaliseEmailForProfile(email) {
	case "david@itak.live":
		return "david"
	case "chris.tcr.2012@gmail.com":
		return "chris"
	}
	return ""
}

// slugify turns an email local part into a people-graph slug:
// lowercase alphanumerics kept, every other run collapsed to one
// hyphen, edges trimmed. An empty result becomes "member";
// uniqueness is uniqueSlug's job (profile_api.go).
func slugify(local string) string {
	var b strings.Builder
	lastHyphen := true // also trims a leading hyphen
	for _, r := range strings.ToLower(local) {
		switch {
		case r >= 'a' && r <= 'z' || r >= '0' && r <= '9':
			b.WriteRune(r)
			lastHyphen = false
		default:
			if !lastHyphen {
				b.WriteByte('-')
				lastHyphen = true
			}
		}
	}
	slug := strings.TrimSuffix(b.String(), "-")
	if slug == "" {
		return "member"
	}
	return slug
}

// signupLimiter is the POST /api/signup budget: the /setup shape
// (5 attempts per 10 minutes per IP by default), enforced inside
// the handler so the budget holds however the route is wired.
// Overrides: CRITIC_SIGNUP_MAX_ATTEMPTS, CRITIC_SIGNUP_WINDOW_SEC.
var signupLimiter = signupLimiterFromEnv()

func signupLimiterFromEnv() *limit.Limiter {
	max := limit.EnvIntOr("CRITIC_SIGNUP_MAX_ATTEMPTS", defaultSignupMaxAttempts)
	winSec := limit.EnvIntOr("CRITIC_SIGNUP_WINDOW_SEC", defaultSignupWindowSec)
	return limit.NewBudgetLimiter(max, time.Duration(winSec)*time.Second, defaultSignupMaxAttempts, defaultSignupWindowSec*time.Second)
}

// resetSignupLimiterForTest swaps in a generous budget so signup
// tests sharing one client IP do not throttle each other.
func ResetSignupLimiterForTest() {
	signupLimiter = limit.NewBudgetLimiter(1000, time.Minute, 1000, time.Minute)
}

// Signup activity is recorded through the activity lane's helper,
// (a *app) logActivity in activity.go, with kind ActivitySignup.

// memberOwnerFor derives the auth owner scope a public signup
// for email receives: the slugified local part, prefixed with
// "member-" when the bare slug would name a reserved scope, so a
// signup for david@anything.example lands in member-david, never
// in david. Collisions with scopes other accounts already hold
// are uniquified inside the auth store's CreateUser; this
// function only has to keep the reserved names out of reach.
// Pure and unit-testable: it reads no store state.
func MemberOwnerFor(email string) auth.Owner {
	slug := slugify(emailLocalPart(email))
	if auth.ReservedOwner(auth.Owner(slug)) {
		return auth.Owner("member-" + slug)
	}
	return auth.Owner(slug)
}

// createAuthUser makes the auth account for a signup. Privileged
// addresses map to their real owners through the operator path;
// the admin address also gets the admin role. Everyone else gets
// the member scope from memberOwnerFor. The account's password
// is random and unclaimed, exactly like admin provisioning:
// sign-in is by email code, and the stored hash exists only
// because the store's account shape requires one.
func (s *Service) createAuthUser(email string) (auth.User, error) {
	password, err := randomPassword()
	if err != nil {
		return auth.User{}, err
	}
	role := auth.RoleUser
	if normaliseEmailForProfile(email) == signupAdminEmail {
		role = auth.RoleAdmin
	}
	switch forcedSlug(email) {
	case "david":
		return s.host.Auth().CreateUserProvisioned(auth.OwnerDavid, email, role, password)
	case "chris":
		return s.host.Auth().CreateUserProvisioned(auth.OwnerChris, email, role, password)
	}
	return s.host.Auth().CreateUser(MemberOwnerFor(email), email, role, password)
}

func (s *Service) HandleSignup(w http.ResponseWriter, r *http.Request) {
	if !signupLimiter.Allow(limit.LoginClientIP(r)) {
		if s.host.Log() != nil {
			s.host.Log().Refuse("signup", "signup_rate_limited", "signup refused: rate limit reached for this client", "ip", limit.LoginClientIP(r))
		}
		webapi.WriteAPIError(w, http.StatusTooManyRequests, "", "too many signup attempts, try again later")
		return
	}
	var body struct {
		Name  string `json:"name"`
		Email string `json:"email"`
		Code  string `json:"code"`
	}
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 1<<20)).Decode(&body); err != nil {
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "bad request")
		return
	}
	email := normaliseEmailForProfile(body.Email)
	name := strings.TrimSpace(body.Name)
	if name == "" {
		name = emailLocalPart(email)
	}
	// The code is the whole proof of address ownership, for new
	// accounts and returning ones alike. A bad, expired, or burned
	// code is the one generic refusal.
	if err := s.host.Auth().VerifyCode(email, auth.CodePurposeSignup, strings.TrimSpace(body.Code)); err != nil {
		if s.host.Log() != nil {
			s.host.Log().Refuse("signup", "signup_code_refused", "signup refused: bad or expired code")
		}
		webapi.WriteAPIError(w, http.StatusUnauthorized, "", "invalid or expired code")
		return
	}
	// Shadow-mode grant comparison (TODO T-B.26 step 1): the
	// local rule decides this signup in both branches below;
	// the AlphaFlux grant source is only asked whether it
	// agrees, and the comparison lands on the diag channel. A
	// no-op while the grant source is not configured.
	s.shadowCheckGrant(r.Context(), email)
	// An address with an account already is a sign-in, not a
	// conflict: the verified code mints that account's session.
	if existing, err := s.host.Auth().GetUserByEmail(email); err == nil {
		if !existing.Approved {
			webapi.WriteAPIError(w, http.StatusUnauthorized, "", "invalid or expired code")
			return
		}
		extra := map[string]any{}
		if p, found, perr := s.profiles().GetProfile(existing.ID); perr == nil && found {
			extra["profile"] = map[string]any{
				"slug": p.Slug, "name": p.Name, "color": p.Color, "role": p.SiteRole,
			}
		}
		if s.host.Log() != nil {
			s.host.Log().Verdict("signup", "signup_existing_signin", "signup with a verified code for an existing account answered as a sign-in", "user_id", existing.ID)
		}
		s.writeSession(w, http.StatusOK, existing, extra)
		return
	}
	user, err := s.createAuthUser(email)
	if err != nil {
		if s.host.Log() != nil {
			s.host.Log().Refuse("signup", "signup_create_failed", "signup account not created", "error", err.Error())
		}
		webapi.WriteAPIError(w, http.StatusBadRequest, "", "could not create the account: check the email address")
		return
	}
	if err := s.host.Auth().SetApproved(user.ID, true); err != nil {
		webapi.WriteAPIError(w, http.StatusInternalServerError, "", "approval failed")
		return
	}
	// The profile is the person's identity for the map and the
	// dashboard: slug, candy color, site role. A save failure is
	// logged, not fatal: /api/me synthesises the same defaults on
	// first read (ensureProfile), so the account is never stuck.
	svc := s.profiles()
	// The slug base is slugBaseFor's, the same derivation the
	// synthesize path uses (profile_api.go): the account's
	// owner scope, which the auth store uniquified atomically
	// at create time, so the slug namespace and the owner
	// namespace cannot diverge the way they did when the first
	// of two same-name signups lost its profile save and the
	// second took the bare slug (security gate round 2,
	// finding 4).
	base := slugBaseFor(user)
	p := Profile{
		UserID:   user.ID,
		Slug:     base,
		Name:     name,
		Color:    colorForEmail(email),
		SiteRole: SiteRoleFor(email),
	}
	// The mint is the atomic one (AssignAndSaveProfile): the
	// stored set is read, the slug chosen, and the record
	// written under the mint lock. A failure saves NOTHING,
	// not even an unchecked slug: the old fallback here saved
	// slug = base whenever the profile set could not be read,
	// which could persist a slug another account already held
	// (security gate round 3, finding 3; synthesizeProfile has
	// always refused on that same error). The account is never
	// stuck either way: /api/me synthesises the same defaults
	// on first read (ensureProfile). On success p carries the
	// slug actually stored.
	minted := false
	if saved, serr := svc.AssignAndSaveProfile(p, base); serr == nil {
		p = saved
		minted = true
	} else if s.host.Log() != nil {
		s.host.Log().Error("signup", "signup_profile_failed", "signup profile could not be saved; it will be synthesised on first /api/me", "user_id", user.ID, "error", serr.Error())
	}
	// On a mint failure nothing may STATE the slug: the
	// response's profile block, the activity line, and the
	// account_created verdict all spoke for the pre-mint p,
	// whose slug was never stored and may never be the
	// account's (the deferred /api/me synthesis decides it
	// against the stored set, and another account can take the
	// base in the meantime). The failure shape therefore omits
	// the profile block, and the logs record the deferral
	// instead of a slug (security gate round 5, finding 4).
	if !minted {
		s.LogActivity(user.ID, ActivitySignup, fmt.Sprintf("role=%s profile=pending", p.SiteRole))
		if s.host.Log() != nil {
			s.host.Log().Verdict("signup", "account_created", "public signup created an account; its profile mint was deferred", "user_id", user.ID, "role", p.SiteRole)
		}
		s.writeSession(w, http.StatusCreated, user, map[string]any{})
		return
	}
	s.LogActivity(user.ID, ActivitySignup, fmt.Sprintf("slug=%s role=%s", p.Slug, p.SiteRole))
	if s.host.Log() != nil {
		s.host.Log().Verdict("signup", "account_created", "public signup created an account", "user_id", user.ID, "slug", p.Slug, "role", p.SiteRole)
	}
	s.writeSession(w, http.StatusCreated, user, map[string]any{
		"profile": map[string]any{
			"slug": p.Slug, "name": p.Name, "color": p.Color, "role": p.SiteRole,
		},
	})
}
