package mailer

import (
	"fmt"
	"html"
	"strings"
)

// Sign-in code email rendering, in the workbench voice. The
// message is built for email clients, not browsers: a table based
// layout, inline CSS only, no images, no external assets, and a
// plain text part that mirrors the HTML. The look is the candy
// palette the workbench wears everywhere else: deep purple ground
// (#1B1035), candy pink (#FF5DA2), cyan (#29D3EE), and the soft
// white text (#F3EFFF).
//
// Format (restated 2026-11-01 in the mail-client detection
// format, matching the console's shipped email): the labelled
// line "Your sign-in code is NNNNNN" leads BOTH parts, the code
// appears once as one plain run of characters inside that line
// (never split across elements, never in an image, never in the
// subject), so mail apps can find it and offer copy or autofill.
// When signInURL is present the email also carries a one-tap
// sign-in button: a separate credential holding the request's
// high-entropy single-use link token (see auth.IssueLinkCode),
// never the code itself. The code never appears in any URL.
// Rendered bodies go only to a Mailer; no code value is ever
// written to a log by this file.

// RenderCodeEmail returns the subject, plain text body, and HTML
// body for a sign-in code message. The code is inserted as given;
// callers pass the 6 digit code from the auth store. signInURL
// empty renders the code-only form used by signup, setup, and
// the mail self-test. expiry is the lifetime phrase the message
// states (for example "10 minutes"), composed by the caller from
// the live code lifetime (auth.ExpiryPhrase), in the ResultEmail
// style: the renderer lays the words out, it does not decide
// them, so the stated lifetime is the enforced lifetime.
func RenderCodeEmail(code, signInURL, expiry string) (subject string, textBody string, htmlBody string) {
	subject = "Your Critic Workbench sign-in code"
	textBody = renderCodeText(code, signInURL, expiry)
	htmlBody = renderCodeHTML(code, signInURL, expiry)
	return subject, textBody, htmlBody
}

func renderCodeText(code, signInURL, expiry string) string {
	var b strings.Builder
	b.WriteString("Your sign-in code is " + code + "\n")
	b.WriteString("\n")
	if signInURL != "" {
		b.WriteString("Tap the button in this email to sign in, or type the code on the sign-in page.\n")
		b.WriteString("Sign-in link: " + signInURL + "\n")
		b.WriteString("\n")
		b.WriteString("The code and the link each work once and expire in " + expiry + ".\n")
	} else {
		b.WriteString("Type the code on the sign-in page.\n")
		b.WriteString("\n")
		b.WriteString("The code works once and expires in " + expiry + ".\n")
	}
	b.WriteString("If you did not request this, ignore this email.\n")
	b.WriteString("Nobody can sign in as you without this code.\n")
	b.WriteString("\n")
	b.WriteString("Critic Workbench. Five identical critics. One gate.\n")
	return b.String()
}

func renderCodeHTML(code, signInURL, expiry string) string {
	safe := html.EscapeString(code)
	button := ""
	footer := "The code works once and expires in " + expiry + "."
	if signInURL != "" {
		button = fmt.Sprintf(`
<tr>
<td align="center" style="padding:22px 40px 4px 40px;font-family:Arial,Helvetica,sans-serif;">
<a href="%s" style="display:inline-block;background-color:#FF5DA2;color:#1B1035;font-size:16px;font-weight:bold;text-decoration:none;padding:13px 30px;border-radius:999px;">Sign in to Critic Workbench</a>
</td>
</tr>
<tr>
<td align="center" style="padding:10px 40px 4px 40px;font-family:Arial,Helvetica,sans-serif;">
<span style="font-size:13.5px;line-height:20px;color:#C2B5EA;">This button signs you in. You can also type the code on the sign-in page instead.</span>
</td>
</tr>`, html.EscapeString(signInURL))
		footer = "The code and the link each work once and expire in " + expiry + "."
	}
	return fmt.Sprintf(`<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Your Critic Workbench sign-in code</title>
</head>
<body style="margin:0;padding:0;background-color:#1B1035;">
<table role="presentation" width="100%%" cellpadding="0" cellspacing="0" border="0" style="background-color:#1B1035;">
<tr>
<td align="center" style="padding:32px 16px 32px 16px;">
<table role="presentation" width="560" cellpadding="0" cellspacing="0" border="0" style="width:560px;max-width:100%%;background-color:#231344;border-radius:16px;">
<tr>
<td style="height:6px;line-height:6px;font-size:6px;background-color:#FF5DA2;background:linear-gradient(90deg,#FF5DA2 0%%,#B18CFF 50%%,#29D3EE 100%%);border-radius:16px 16px 0 0;">&nbsp;</td>
</tr>
<tr>
<td align="center" style="padding:32px 40px 8px 40px;font-family:Arial,Helvetica,sans-serif;">
<span style="font-size:26px;font-weight:bold;letter-spacing:6px;color:#F3EFFF;">CRITIC WORKBENCH</span>
</td>
</tr>
<tr>
<td align="center" style="padding:0 40px 8px 40px;font-family:Arial,Helvetica,sans-serif;">
<span style="font-size:13px;letter-spacing:3px;color:#29D3EE;">SIGN-IN CODE</span>
</td>
</tr>
<tr>
<td align="center" style="padding:20px 40px 8px 40px;">
<table role="presentation" cellpadding="0" cellspacing="0" border="0" style="background-color:#120826;border:1px solid #FF5DA2;border-radius:12px;">
<tr>
<td align="center" style="padding:22px 36px 22px 36px;font-family:Arial,Helvetica,sans-serif;">
<span style="font-size:20px;color:#F3EFFF;">Your sign-in code is <strong style="font-family:'Courier New',Courier,monospace;font-size:24px;letter-spacing:2px;color:#FFFFFF;">%s</strong></span>
</td>
</tr>
</table>
</td>
</tr>%s
<tr>
<td align="center" style="padding:16px 40px 4px 40px;font-family:Arial,Helvetica,sans-serif;">
<span style="font-size:14px;line-height:21px;color:#FFD23F;">%s</span>
</td>
</tr>
<tr>
<td align="center" style="padding:4px 40px 28px 40px;font-family:Arial,Helvetica,sans-serif;">
<span style="font-size:13px;line-height:20px;color:#C2B5EA;">If you did not request this, ignore this email.<br>Nobody can sign in as you without this code.</span>
</td>
</tr>
<tr>
<td style="height:6px;line-height:6px;font-size:6px;background-color:#29D3EE;background:linear-gradient(90deg,#29D3EE 0%%,#B18CFF 50%%,#FF5DA2 100%%);">&nbsp;</td>
</tr>
<tr>
<td align="center" style="padding:16px 40px 24px 40px;font-family:Arial,Helvetica,sans-serif;background-color:#120826;border-radius:0 0 16px 16px;">
<span style="font-size:11px;letter-spacing:2px;color:#AB9BDC;">CRITIC WORKBENCH &middot; FIVE IDENTICAL CRITICS &middot; ONE GATE</span>
</td>
</tr>
</table>
</td>
</tr>
</table>
</body>
</html>
`, safe, button, footer)
}

// ResultEmail is the content of a run results email (David's
// order 2026-11-07: when a run finishes, the workbench emails
// the results to the run's owner). Every field is plain words
// composed by the caller; the renderer only lays them out, so
// no raw JSON or internal wording can leak into an inbox.
type ResultEmail struct {
	TitleLine   string // what was reviewed (the run title)
	SourceLine  string // the source, repo and commit included; may be empty
	Headline    string // the verdict word, or the single-critic finish line
	BasisLine   string // one plain sentence saying why
	CountsLine  string // merged problem counts; empty on a failed run
	TopFindings []ResultTopFinding
	RunURL      string
	// AltLine is one extra plain line after the results
	// link (the workbench link when the main link points at
	// the filed copy in the results repo). May be empty.
	AltLine       string
	Failed        bool
	FailureReason string // plain words; only read when Failed
}

// ResultTopFinding is one of the most serious merged problems,
// with the rulebook item it answers when it has one.
type ResultTopFinding struct {
	Severity    string
	Title       string
	ChecklistID string
}

// RenderResultEmail returns the subject, plain text body, and
// HTML body for a results message, in the same shell as the
// sign-in code email.
func RenderResultEmail(r ResultEmail) (subject string, textBody string, htmlBody string) {
	subject = "Critic Workbench results: " + r.Headline
	if r.Failed {
		subject = "Critic Workbench: your review could not finish"
	}
	if t := strings.TrimSpace(r.TitleLine); t != "" {
		subject += ": " + t
	}
	if len([]rune(subject)) > 110 {
		subject = string([]rune(subject)[:107]) + "..."
	}
	return subject, renderResultText(r), renderResultHTML(r)
}

func renderResultText(r ResultEmail) string {
	var b strings.Builder
	if r.Failed {
		b.WriteString("Your review could not finish.\n\n")
	} else {
		b.WriteString("Your review finished.\n\n")
	}
	b.WriteString("What was reviewed: " + r.TitleLine + "\n")
	if r.SourceLine != "" {
		b.WriteString("Source: " + r.SourceLine + "\n")
	}
	b.WriteString("\n")
	if r.Failed {
		b.WriteString("What happened: " + r.FailureReason + "\n")
		b.WriteString("Nothing was scored.\n")
	} else {
		b.WriteString("Verdict: " + r.Headline + "\n")
		if r.BasisLine != "" {
			b.WriteString(r.BasisLine + "\n")
		}
		if r.CountsLine != "" {
			b.WriteString("\n" + r.CountsLine + "\n")
		}
		if len(r.TopFindings) > 0 {
			b.WriteString("\nThe most serious problems:\n")
			for _, f := range r.TopFindings {
				b.WriteString("- [" + strings.ToUpper(f.Severity) + "] " + f.Title)
				if f.ChecklistID != "" {
					b.WriteString(" (rulebook " + f.ChecklistID + ")")
				}
				b.WriteString("\n")
			}
		}
	}
	b.WriteString("\nSee the full results: " + r.RunURL + "\n")
	if r.AltLine != "" {
		b.WriteString(r.AltLine + "\n")
	}
	b.WriteString("\nCritic Workbench. Five identical critics. One gate.\n")
	return b.String()
}

func renderResultHTML(r ResultEmail) string {
	esc := html.EscapeString
	var inner strings.Builder
	if r.Failed {
		inner.WriteString(`<p style="font-size:16px;line-height:24px;color:#FFFFFF;margin:0 0 12px 0;">Your review could not finish.</p>`)
	} else {
		inner.WriteString(`<p style="font-size:16px;line-height:24px;color:#FFFFFF;margin:0 0 12px 0;">Your review finished.</p>`)
	}
	inner.WriteString(`<p style="font-size:14px;line-height:21px;color:#C2B5EA;margin:0 0 6px 0;">What was reviewed: <span style="color:#FFFFFF;">` + esc(r.TitleLine) + `</span></p>`)
	if r.SourceLine != "" {
		inner.WriteString(`<p style="font-size:14px;line-height:21px;color:#C2B5EA;margin:0 0 6px 0;">Source: <span style="color:#FFFFFF;">` + esc(r.SourceLine) + `</span></p>`)
	}
	if r.Failed {
		inner.WriteString(`<p style="font-size:14px;line-height:21px;color:#C2B5EA;margin:12px 0 6px 0;">What happened: <span style="color:#FFFFFF;">` + esc(r.FailureReason) + `</span></p>`)
		inner.WriteString(`<p style="font-size:14px;line-height:21px;color:#C2B5EA;margin:0 0 6px 0;">Nothing was scored.</p>`)
	} else {
		inner.WriteString(`<p style="font-size:20px;line-height:26px;color:#FF5DA2;font-weight:bold;margin:14px 0 4px 0;">` + esc(r.Headline) + `</p>`)
		if r.BasisLine != "" {
			inner.WriteString(`<p style="font-size:14px;line-height:21px;color:#C2B5EA;margin:0 0 6px 0;">` + esc(r.BasisLine) + `</p>`)
		}
		if r.CountsLine != "" {
			inner.WriteString(`<p style="font-size:14px;line-height:21px;color:#FFFFFF;margin:10px 0 6px 0;">` + esc(r.CountsLine) + `</p>`)
		}
		if len(r.TopFindings) > 0 {
			inner.WriteString(`<p style="font-size:14px;line-height:21px;color:#C2B5EA;margin:12px 0 4px 0;">The most serious problems:</p>`)
			for _, f := range r.TopFindings {
				line := "[" + strings.ToUpper(f.Severity) + "] " + f.Title
				if f.ChecklistID != "" {
					line += " (rulebook " + f.ChecklistID + ")"
				}
				inner.WriteString(`<p style="font-size:14px;line-height:21px;color:#FFFFFF;margin:0 0 4px 0;">` + esc(line) + `</p>`)
			}
		}
	}
	alt := ""
	if r.AltLine != "" {
		alt = `<p style="font-size:13px;line-height:19px;color:#C2B5EA;margin:10px 0 0 0;">` + esc(r.AltLine) + `</p>`
	}
	return fmt.Sprintf(`<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>Critic Workbench results</title>
</head>
<body style="margin:0;padding:0;background-color:#1B1035;">
<table role="presentation" width="100%%" cellpadding="0" cellspacing="0" border="0" style="background-color:#1B1035;">
<tr>
<td align="center" style="padding:28px 16px 8px 16px;font-family:Arial,Helvetica,sans-serif;">
<span style="font-size:22px;font-weight:bold;color:#FFFFFF;">Critic Workbench</span>
</td>
</tr>
<tr>
<td align="center" style="padding:10px 40px 4px 40px;font-family:Arial,Helvetica,sans-serif;">
%s
</td>
</tr>
<tr>
<td align="center" style="padding:22px 40px 4px 40px;font-family:Arial,Helvetica,sans-serif;">
<a href="%s" style="display:inline-block;background-color:#FF5DA2;color:#1B1035;font-size:16px;font-weight:bold;text-decoration:none;padding:13px 30px;border-radius:999px;">See the full results</a>
%s
</td>
</tr>
<tr>
<td align="center" style="padding:16px 40px 30px 40px;font-family:Arial,Helvetica,sans-serif;">
<span style="font-size:12.5px;line-height:18px;color:#8F83B8;">Critic Workbench. Five identical critics. One gate.</span>
</td>
</tr>
</table>
</body>
</html>
`, inner.String(), esc(r.RunURL), alt)
}
