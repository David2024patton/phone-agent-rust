package acctdoors

// Shadow-mode wiring for the AlphaFlux grant source (TODO
// T-B.26, step 1 of 3). The seam (internal/grants) reads the
// one AlphaFlux user database's product_grant table; in this
// step it decides nothing. Signup still runs on the local
// privileged rule (signup_api.go), and after that rule has
// spoken, the grant source is asked the same question and the
// comparison lands on the diag channel, so the later flip step
// can be evidence based instead of a leap.
//
// The comparison is the owner-space question, stated plainly:
// locally, a privileged address gets an owner space and anyone
// else gets a member space; from the AlphaFlux database, a
// live "critic" grant is what would give a person an owner
// space. Agree and disagree are both recorded, with the email
// and both decisions, and a lookup failure is its own event:
// the local decision stands either way in this step.

import (
	"context"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/grants"
)

// shadowGrantTimeout bounds the shadow lookup inside a signup
// request: evidence gathering must never hold a person's
// signup hostage to a slow grant source. The grants client's
// own HTTP timeout is the outer bound for direct callers.
const shadowGrantTimeout = 10 * time.Second

// newGrantChecker builds the grant seam from the app config
// and records the boot state on the diag channel: configured
// (shadow mode on, the local rule still decides) or off (the
// local rule decides alone). The credential is never logged.
func NewGrantChecker(cfg config.Config, logger *diag.Logger) grants.Checker {
	checker := grants.New(grants.Config{
		URL: cfg.AFDBURL, User: cfg.AFDBUser, Pass: cfg.AFDBPass,
		CacheTTL: cfg.AFDBCacheTTL(),
	}, logger)
	if checker.Configured() {
		logger.Info("grants", "grant_source_configured", "AlphaFlux grant source configured; signup runs in shadow mode and the local rule still decides access", "url", cfg.AFDBURL)
	} else {
		logger.Info("grants", "grant_source_off", "AlphaFlux grant source not configured; the local privileged rule decides access")
	}
	return checker
}

// runGrantProbe is the boot self-check for the grant source,
// in the mail probe's spirit (mail_settings_api.go): when the
// source is configured it attempts a signin and records the
// outcome immediately, so a dead grant source is a boot diag
// refusal, not a surprise at the flip step.
func (s *Service) RunGrantProbe(ctx context.Context) {
	if s.host.Grants() == nil || !s.host.Grants().Configured() {
		return
	}
	if err := s.host.Grants().Probe(ctx); err != nil {
		if s.host.Log() != nil {
			s.host.Log().Refuse("grants", "grant_source_probe_failed", "AlphaFlux grant source self-check failed: signin did not succeed", "error", err.Error())
		}
		return
	}
	if s.host.Log() != nil {
		s.host.Log().Verdict("grants", "grant_source_probe_ok", "AlphaFlux grant source self-check passed: signin succeeded")
	}
}

// shadowCheckGrant runs the shadow comparison for one signup
// email. The local rule's decision (siteRoleFor) is computed
// here exactly as the signup flow computes it, the grant
// source is asked for its answer, and the pair is recorded.
// It never changes the signup outcome.
func (s *Service) shadowCheckGrant(ctx context.Context, email string) {
	if s.host.Grants() == nil || !s.host.Grants().Configured() || s.host.Log() == nil {
		return
	}
	local := SiteRoleFor(email)
	localOwner := local == SiteRoleOwner
	lookupCtx, cancel := context.WithTimeout(ctx, shadowGrantTimeout)
	defer cancel()
	granted, err := s.host.Grants().Granted(lookupCtx, email)
	if err != nil {
		s.host.Log().Error("signup", "grant_shadow_error", "grant source lookup failed during the signup shadow check; the local rule's decision stands", "email", email, "local", local, "error", err.Error())
		return
	}
	grantDecision := "absent"
	if granted {
		grantDecision = "granted"
	}
	s.host.Log().Verdict("signup", "grant_shadow_check", "signup shadow check: the local rule and the AlphaFlux grant source were compared; the local rule's decision stands",
		"email", email, "local", local, "grant", grantDecision, "agree", localOwner == granted)
}
