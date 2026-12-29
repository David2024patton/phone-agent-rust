package settingsdoors

// Mail self-check surface (safeguard, David 2026-10-31).
//
// The day the Titan sender went live, the workbench mail path
// failed in ways a user found before any operator did: no SMTP
// configured at all (codes went to the server log while screens
// said a code was sent), then a display-name envelope the
// provider rejected. These endpoints make the delivery path a
// checked state instead of an assumption:
//
//	GET  /api/settings/mail       admin only; configured state,
//	                              host, and the last probe outcome
//	POST /api/settings/mail/test  admin only; mints a test code
//	                              to the admin's own address and
//	                              reports the TRUE outcome
//
// The public code doors answer {"sent": true} unconditionally
// (enumeration safety). This admin surface is the opposite by
// design: it never reports a send that did not happen. A probe
// also runs once at boot (buildServer), so a dead path lands on
// the diag channel as mail_probe_failed immediately.

import (
	"context"
	"net/http"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/mailer"
	"criticworkbench/internal/webapi"
)

// mailProbeTimeout bounds one self-check so a hung provider
// cannot wedge the settings surface or the boot path.
const mailProbeTimeout = 20 * time.Second

// mailConfigured reports whether the app's mailer can really
// send (it implements mailer.Prober), and its host when known.
func (s *Service) MailConfigured() (bool, string) {
	m := s.host.CodeMailer()
	if _, ok := m.(mailer.Prober); !ok {
		return false, ""
	}
	host := ""
	if h, ok := m.(interface{ Host() string }); ok {
		host = h.Host()
	}
	return true, host
}

// mailProbeState reads the last recorded probe outcome: "not_run"
// before the first probe, "ok" after a pass, otherwise the
// failure text.
func (s *Service) MailProbeState() string {
	s.probeMu.Lock()
	defer s.probeMu.Unlock()
	if s.probeState == "" {
		return "not_run"
	}
	return s.probeState
}

// runMailProbe executes one self-check and records the outcome
// on the app and the diag channel.
func (s *Service) RunMailProbe(ctx context.Context) {
	prober, ok := s.host.CodeMailer().(mailer.Prober)
	if !ok {
		return
	}
	ctx, cancel := context.WithTimeout(ctx, mailProbeTimeout)
	defer cancel()
	err := prober.Probe(ctx)
	s.probeMu.Lock()
	if err == nil {
		s.probeState = "ok"
	} else {
		s.probeState = err.Error()
	}
	s.probeMu.Unlock()
	if s.host.Log() != nil {
		if err == nil {
			s.host.Log().Verdict("auth", "mail_probe_ok", "mail self-check passed: the configured SMTP path connects and authenticates")
		} else {
			s.host.Log().Refuse("auth", "mail_probe_failed", "mail self-check failed: sign-in codes cannot be delivered right now", "error", err.Error())
		}
	}
}

func (s *Service) HandleGetMailSetting(w http.ResponseWriter, r *http.Request) {
	if _, ok := s.host.RequireAdmin(w, r); !ok {
		return
	}
	configured, host := s.MailConfigured()
	kind := mailer.KindLogFallback
	if configured {
		kind = mailer.KindSMTP
	}
	if s.host.MailKind() != "" {
		kind = s.host.MailKind()
	}
	webapi.WriteJSON(w, http.StatusOK, map[string]any{
		"configured": configured,
		"kind":       kind,
		"smtp_host":  host,
		"probe":      s.MailProbeState(),
	})
}

func (s *Service) HandleTestMailSetting(w http.ResponseWriter, r *http.Request) {
	admin, ok := s.host.RequireAdmin(w, r)
	if !ok {
		return
	}
	configured, _ := s.MailConfigured()
	if !configured {
		// Lane 7 gate fix round 1: this door kept the old
		// string-error shape beside {"sent": false}; the code
		// doors in codelogin.go carry the same sibling through
		// the contract helper, and so does this one now.
		webapi.WriteAPIErrorFields(w, http.StatusServiceUnavailable, "", "mail is not configured: sign-in codes are delivered to the server log only", map[string]any{"sent": false})
		return
	}
	if !s.host.IssueAndSendCode(r.Context(), admin.Email, auth.CodePurposeTest) {
		s.RunMailProbe(r.Context())
		webapi.WriteAPIErrorFields(w, http.StatusBadGateway, "", "the test email could not be sent; the probe state carries the latest check", map[string]any{"sent": false})
		return
	}
	s.RunMailProbe(r.Context())
	webapi.WriteJSON(w, http.StatusOK, map[string]any{
		"sent": true,
		"to":   admin.Email,
	})
}
