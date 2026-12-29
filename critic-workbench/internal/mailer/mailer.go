// Package mailer delivers sign-in codes for the workbench's
// email-code sign-in (David's no-passwords rule, 2026-10-30: people
// sign in with an email address and a 6 digit code, never a
// password).
//
// Mailer is the seam. Production uses the SMTP implementation
// below (standard library net/smtp only). Any environment without
// SMTP configured gets LogMailer, which writes the code to the
// server diag log only: never to an HTTP response, never to a
// client. Since Lane 6 item 10 (Critic 9, 2026-12-07) the
// LogMailer writes the code ONLY when the deployment has
// explicitly allowed code logging (Config.AllowLogCodes,
// CRITIC_ALLOW_LOG_CODES=1); otherwise it refuses, because a
// sign-in code in a log file is a credential in a log file.
// The raw code leaves this package only through a Mailer.
package mailer

import (
	"context"
	"crypto/rand"
	"crypto/tls"
	"encoding/hex"
	"errors"
	"fmt"
	"mime"
	"net"
	netmail "net/mail"
	"net/smtp"
	"strings"
	"time"

	"criticworkbench/internal/auth"
	"criticworkbench/internal/diag"
)

// Mailer sends one sign-in code to one email address. signInURL,
// when non-empty, is the one-tap sign-in link carrying the
// request's single-use link token; the email renders it as the
// sign-in button under the code. Callers pass an empty URL for
// the flows that must not mint a session from a link click
// (signup, setup, the mail self-test); those emails carry the
// code alone.
type Mailer interface {
	SendCode(ctx context.Context, to string, code string, signInURL string) error
	// Send delivers a fully rendered message (subject, plain
	// text body, HTML body). The results email rides it; the
	// sender, envelope, and transport are the same path the
	// sign-in codes use.
	Send(ctx context.Context, to string, subject string, textBody string, htmlBody string) error
}

// Config holds the SMTP settings. Host empty means SMTP is not
// configured and New falls back to LogMailer. Port 0 defaults to
// 587 (submission, STARTTLS when offered); port 465 selects
// implicit TLS. From empty defaults to User.
type Config struct {
	Host string
	Port int
	User string
	Pass string
	From string
	// AllowLogCodes permits the LogMailer to write sign-in
	// codes to the diag log (Lane 6 item 10). It is off by
	// default and refused at boot on the public deployment
	// (config validation): codes in logs are a private
	// deployment's operator convenience, never a public
	// server's behavior.
	AllowLogCodes bool
	// CodeTTL is the sign-in code lifetime the rendered email
	// states. Zero means the auth store's shipped default
	// (auth.CodeTTL, 10 minutes); the server passes its
	// configured value (config SignInCodeTTLSec) so the
	// lifetime the email promises is the lifetime the store
	// enforces (the CODE-HARD-001 fix, 2026-12-09: the email
	// used to restate a compiled 10 minutes of its own).
	CodeTTL time.Duration
}

// Mailer kinds, reported on the boot diag line so an operator can
// see which delivery path is live without reading config.
const (
	KindSMTP        = "mail_smtp"
	KindLogFallback = "mail_log_fallback"
)

// New builds the mailer for cfg: an SMTPMailer when a host is
// configured, otherwise the LogMailer fallback. It also returns
// the kind constant for the boot diag line.
func New(cfg Config, log *diag.Logger) (Mailer, string) {
	if log == nil {
		log = diag.Discard("mailer")
	}
	if strings.TrimSpace(cfg.Host) == "" {
		return &LogMailer{log: log, allowLogCodes: cfg.AllowLogCodes}, KindLogFallback
	}
	return &SMTPMailer{cfg: cfg, log: log}, KindSMTP
}

// LogMailer is the delivery path for environments with no SMTP
// configured: when the deployment allows it (allowLogCodes,
// CRITIC_ALLOW_LOG_CODES=1) the code is written to the diag log
// (module "auth", event "auth_code_logged") with the address and
// the code, so an operator running the server can complete a
// sign-in by reading the log. When it is not allowed, SendCode
// refuses without logging the code: the sign-in fails loudly
// rather than leaving a credential in a log nobody opted into.
// It is a fallback, not a feature: the moment CRITIC_SMTP_*
// is configured, real mail replaces it.
type LogMailer struct {
	log           *diag.Logger
	allowLogCodes bool
}

// SendCode logs the code for log-based delivery. The link token
// is a credential and is never logged; the line records only
// that the request carried a one-tap link, which an operator
// completes by typing the code like everyone else.
// Send records a rendered message in the log instead of
// delivering it: the no-SMTP fallback every caller can rely on
// never to block the work that produced the message.
func (m *LogMailer) Send(_ context.Context, to string, subject string, _ string, _ string) error {
	m.log.Info("mail", "mail_logged", "message delivered to the server log only (no SMTP configured)", "email", to, "subject", subject)
	return nil
}

func (m *LogMailer) SendCode(_ context.Context, to string, code string, signInURL string) error {
	if !m.allowLogCodes {
		// The refusal names the state and the knob, and
		// never the code (Lane 6 item 10).
		m.log.Refuse("auth", "auth_code_logging_off", "sign-in code was not logged: code logging is off and no SMTP is configured to deliver it", "email", to, "link_included", signInURL != "")
		return errors.New("mailer: sign-in code cannot be delivered: no SMTP configured and code logging is off (set CRITIC_ALLOW_LOG_CODES=1 on a private deployment to allow log delivery)")
	}
	m.log.Info("auth", "auth_code_logged", "sign-in code delivered to the server log only (no SMTP configured)", "email", to, "code", code, "link_included", signInURL != "")
	return nil
}

// SMTPMailer sends the code email over SMTP using only the
// standard library. STARTTLS is used when the server offers it on
// submission ports; port 465 dials TLS directly.
type SMTPMailer struct {
	cfg Config
	log *diag.Logger
}

func (m *SMTPMailer) port() int {
	if m.cfg.Port == 0 {
		return 587
	}
	return m.cfg.Port
}

func (m *SMTPMailer) from() string {
	if m.cfg.From != "" {
		return m.cfg.From
	}
	return m.cfg.User
}

// envelopeFrom is the bare address the SMTP envelope requires,
// derived from the configured From, which may carry a display name
// ("AlphaFlux <mail@alphaflux.net>"). A display name in MAIL FROM
// is rejected by providers (Titan answers 550 5.4.6 invalid mail
// address, found live 2026-10-31 on the first real send after the
// Titan wiring); the message header keeps the full form. An
// unparseable From passes through unchanged so the failure stays
// loud at the server instead of being masked here.
func (m *SMTPMailer) envelopeFrom() string {
	if parsed, err := netmail.ParseAddress(m.from()); err == nil {
		return parsed.Address
	}
	return m.from()
}

// codeTTL is the sign-in code lifetime the email states: the
// configured value, or the auth store's shipped default when
// Config.CodeTTL is unset.
func (m *SMTPMailer) codeTTL() time.Duration {
	if m.cfg.CodeTTL > 0 {
		return m.cfg.CodeTTL
	}
	return auth.CodeTTL
}

// SendCode renders the code email and delivers it to to.
func (m *SMTPMailer) SendCode(ctx context.Context, to string, code string, signInURL string) error {
	subject, textBody, htmlBody := RenderCodeEmail(code, signInURL, auth.ExpiryPhrase(m.codeTTL()))
	addr := net.JoinHostPort(m.cfg.Host, fmt.Sprintf("%d", m.port()))
	if err := m.deliver(ctx, addr, to, subject, textBody, htmlBody); err != nil {
		m.log.Refuse("auth", "mail_send_failed", "sign-in code email could not be sent", "email", to, "error", err.Error())
		return err
	}
	m.log.Info("auth", "mail_sent", "sign-in code email sent", "email", to)
	return nil
}

// Send delivers one rendered message over the same SMTP path
// as SendCode. Delivery errors return to the caller wrapped;
// the caller owns the diag line, because only it knows what
// the message was about (a results email carries its run id).
func (m *SMTPMailer) Send(ctx context.Context, to string, subject string, textBody string, htmlBody string) error {
	addr := net.JoinHostPort(m.cfg.Host, fmt.Sprintf("%d", m.port()))
	if err := m.deliver(ctx, addr, to, subject, textBody, htmlBody); err != nil {
		return err
	}
	m.log.Info("mail", "mail_sent", "message sent", "email", to, "subject", subject)
	return nil
}

// Prober is the mail self-check seam (safeguard, David
// 2026-10-31): a configured mailer proves its sending path on
// demand, so a dead or misconfigured path is a visible state
// instead of a user discovering it at the sign-in screen. Only
// the SMTP mailer implements it; the log fallback's absence from
// the interface IS its status (not configured).
type Prober interface {
	// Probe connects and authenticates without sending anything.
	Probe(ctx context.Context) error
}

// Host reports the configured SMTP host, for operator surfaces.
func (m *SMTPMailer) Host() string {
	return m.cfg.Host
}

// Probe dials the configured server, negotiates TLS the same way
// a real send does, authenticates, and issues NOOP: everything a
// send needs except the message itself.
func (m *SMTPMailer) Probe(ctx context.Context) error {
	addr := net.JoinHostPort(m.cfg.Host, fmt.Sprintf("%d", m.port()))
	client, err := m.connect(ctx, addr)
	if err != nil {
		return err
	}
	defer client.Close()
	if err := client.Noop(); err != nil {
		return fmt.Errorf("mailer: smtp noop: %w", err)
	}
	return client.Quit()
}

// connect opens the SMTP connection in the shape the configured
// port calls for and authenticates when a user is set. The caller
// owns the returned client.
func (m *SMTPMailer) connect(ctx context.Context, addr string) (*smtp.Client, error) {
	var client *smtp.Client
	if m.port() == 465 {
		tlsCfg := &tls.Config{ServerName: m.cfg.Host, MinVersion: tls.VersionTLS12}
		d := &net.Dialer{}
		conn, err := tls.DialWithDialer(d, "tcp", addr, tlsCfg)
		if err != nil {
			return nil, fmt.Errorf("mailer: smtp tls dial: %w", err)
		}
		client, err = smtp.NewClient(conn, m.cfg.Host)
		if err != nil {
			_ = conn.Close()
			return nil, fmt.Errorf("mailer: smtp client: %w", err)
		}
	} else {
		d := &net.Dialer{}
		conn, err := d.DialContext(ctx, "tcp", addr)
		if err != nil {
			return nil, fmt.Errorf("mailer: smtp dial: %w", err)
		}
		client, err = smtp.NewClient(conn, m.cfg.Host)
		if err != nil {
			_ = conn.Close()
			return nil, fmt.Errorf("mailer: smtp client: %w", err)
		}
		if ok, _ := client.Extension("STARTTLS"); ok {
			tlsCfg := &tls.Config{ServerName: m.cfg.Host, MinVersion: tls.VersionTLS12}
			if err := client.StartTLS(tlsCfg); err != nil {
				_ = client.Close()
				return nil, fmt.Errorf("mailer: smtp starttls: %w", err)
			}
		}
	}
	if m.cfg.User != "" {
		auth := smtp.PlainAuth("", m.cfg.User, m.cfg.Pass, m.cfg.Host)
		if err := client.Auth(auth); err != nil {
			_ = client.Close()
			return nil, fmt.Errorf("mailer: smtp auth: %w", err)
		}
	}
	return client, nil
}

// deliver sends one message carrying both the text and HTML
// forms over a connect() session.
func (m *SMTPMailer) deliver(ctx context.Context, addr, to, subject, textBody, htmlBody string) error {
	msg, err := mimeMessage(m.from(), to, subject, textBody, htmlBody)
	if err != nil {
		return err
	}
	client, err := m.connect(ctx, addr)
	if err != nil {
		return err
	}
	defer client.Close()
	if err := client.Mail(m.envelopeFrom()); err != nil {
		return fmt.Errorf("mailer: smtp mail from: %w", err)
	}
	if err := client.Rcpt(to); err != nil {
		return fmt.Errorf("mailer: smtp rcpt: %w", err)
	}
	wc, err := client.Data()
	if err != nil {
		return fmt.Errorf("mailer: smtp data: %w", err)
	}
	if _, err := wc.Write(msg); err != nil {
		return fmt.Errorf("mailer: smtp write: %w", err)
	}
	if err := wc.Close(); err != nil {
		return fmt.Errorf("mailer: smtp close data: %w", err)
	}
	return client.Quit()
}

// mimeMessage assembles a multipart/alternative message: the
// plain text part first, then the HTML part, under a random
// boundary.
func mimeMessage(from, to, subject, textBody, htmlBody string) ([]byte, error) {
	boundaryBytes := make([]byte, 18)
	if _, err := rand.Read(boundaryBytes); err != nil {
		return nil, fmt.Errorf("mailer: drawing mail boundary: %w", err)
	}
	boundary := "criticworkbench-" + hex.EncodeToString(boundaryBytes)
	var b strings.Builder
	b.WriteString("From: " + from + "\r\n")
	b.WriteString("To: " + to + "\r\n")
	b.WriteString("Subject: " + mime.QEncoding.Encode("utf-8", subject) + "\r\n")
	b.WriteString("MIME-Version: 1.0\r\n")
	b.WriteString("Content-Type: multipart/alternative; boundary=\"" + boundary + "\"\r\n")
	b.WriteString("\r\n")
	b.WriteString("--" + boundary + "\r\n")
	b.WriteString("Content-Type: text/plain; charset=utf-8\r\n")
	b.WriteString("Content-Transfer-Encoding: 8bit\r\n")
	b.WriteString("\r\n")
	b.WriteString(textBody)
	b.WriteString("\r\n")
	b.WriteString("--" + boundary + "\r\n")
	b.WriteString("Content-Type: text/html; charset=utf-8\r\n")
	b.WriteString("Content-Transfer-Encoding: 8bit\r\n")
	b.WriteString("\r\n")
	b.WriteString(htmlBody)
	b.WriteString("\r\n")
	b.WriteString("--" + boundary + "--\r\n")
	return []byte(b.String()), nil
}
