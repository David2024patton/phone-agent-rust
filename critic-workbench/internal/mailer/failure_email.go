package mailer

// The exhaustion failure email (release 1.10.0, David's
// order 2026-11-18): when a run has used up its attempts,
// the one failure email carries the debugging payload, not
// a one line note. Every field is composed by the caller
// from the run record; the renderer only lays it out. The
// raw error text appears here on purpose: this email is the
// debugging surface, addressed to the run's owner, and the
// plain reason alone left the 2026-11-18 failure flood
// undiagnosable from the inbox.

import (
	"fmt"
	"html"
	"strings"
	"time"
)

// FailureAttempt is one failed attempt of the run, as the
// failure email reports it.
type FailureAttempt struct {
	Number       int
	Stage        string
	Reason       string
	Error        string
	ErrorTypes   string
	JudgeRoute   string
	Model        string
	StartedAt    time.Time
	EndedAt      time.Time
	InputTokens  int
	OutputTokens int
}

// FailureStageLine is one row of the run's stage board at
// the moment the last attempt stopped.
type FailureStageLine struct {
	ID     string
	Status string
	Detail string
}

// FailureEmail is the content of the exhaustion failure
// message.
type FailureEmail struct {
	TitleLine  string
	SourceLine string
	RunURL     string
	RunID      string
	Mode       string
	Profile    string
	JudgeRoute string
	Model      string
	Attempts   []FailureAttempt
	Stages     []FailureStageLine
	// InputTokens and OutputTokens are the run's totals
	// across every attempt.
	InputTokens  int
	OutputTokens int
	// Note explains, when it is not the plain attempt cap,
	// why no further attempt will be made (for example that
	// the run's material was not retained across a restart,
	// so an automatic retry was impossible). May be empty.
	Note string
}

// RenderFailureEmail returns the subject, plain text body,
// and HTML body for the exhaustion failure message, in the
// same shell as the results email.
func RenderFailureEmail(f FailureEmail) (subject string, textBody string, htmlBody string) {
	subject = fmt.Sprintf("Critic Workbench: your review could not finish after %d attempts", len(f.Attempts))
	if t := strings.TrimSpace(f.TitleLine); t != "" {
		subject += ": " + t
	}
	if len([]rune(subject)) > 110 {
		subject = string([]rune(subject)[:107]) + "..."
	}
	return subject, renderFailureText(f), renderFailureHTML(f)
}

func failureWhen(t time.Time) string {
	if t.IsZero() {
		return "not recorded"
	}
	return t.UTC().Format("2006-01-02 15:04:05 UTC")
}

func renderFailureText(f FailureEmail) string {
	var b strings.Builder
	fmt.Fprintf(&b, "Your review could not finish. It was tried %d times; every attempt stopped, and no further attempt will be made automatically.\n\n", len(f.Attempts))
	b.WriteString("What was reviewed: " + f.TitleLine + "\n")
	if f.SourceLine != "" {
		b.WriteString("Source: " + f.SourceLine + "\n")
	}
	b.WriteString("Run id: " + f.RunID + "\n")
	if f.Mode != "" {
		b.WriteString("Mode: " + f.Mode + "\n")
	}
	if f.Profile != "" {
		b.WriteString("Profile: " + f.Profile + "\n")
	}
	if f.JudgeRoute != "" {
		b.WriteString("Judge route: " + f.JudgeRoute + "\n")
	}
	if f.Model != "" {
		b.WriteString("Model: " + f.Model + "\n")
	}
	for _, att := range f.Attempts {
		fmt.Fprintf(&b, "\nAttempt %d: stopped at the %s stage.\n", att.Number, att.Stage)
		fmt.Fprintf(&b, "  When: %s to %s\n", failureWhen(att.StartedAt), failureWhen(att.EndedAt))
		b.WriteString("  What happened: " + att.Reason + "\n")
		if att.JudgeRoute != "" || att.Model != "" {
			fmt.Fprintf(&b, "  Judge: route %s, model %s\n", att.JudgeRoute, att.Model)
		}
		fmt.Fprintf(&b, "  Tokens: %d in, %d out\n", att.InputTokens, att.OutputTokens)
		if att.Error != "" {
			b.WriteString("  Error: " + att.Error + "\n")
		}
		if att.ErrorTypes != "" {
			b.WriteString("  Error types: " + att.ErrorTypes + "\n")
		}
	}
	if len(f.Stages) > 0 {
		b.WriteString("\nStage board when the last attempt stopped:\n")
		for _, s := range f.Stages {
			line := "  - " + s.ID + ": " + s.Status
			if s.Detail != "" {
				line += " (" + s.Detail + ")"
			}
			b.WriteString(line + "\n")
		}
	}
	fmt.Fprintf(&b, "\nTotal tokens across all attempts: %d in, %d out.\n", f.InputTokens, f.OutputTokens)
	if f.Note != "" {
		b.WriteString(f.Note + "\n")
	}
	b.WriteString("Nothing was scored.\n")
	b.WriteString("\nSee the run: " + f.RunURL + "\n")
	b.WriteString("\nCritic Workbench. Five identical critics. One gate.\n")
	return b.String()
}

func renderFailureHTML(f FailureEmail) string {
	esc := html.EscapeString
	var inner strings.Builder
	inner.WriteString(`<p style="font-size:16px;line-height:24px;color:#FFFFFF;margin:0 0 12px 0;">Your review could not finish.</p>`)
	fmt.Fprintf(&inner, `<p style="font-size:14px;line-height:21px;color:#C2B5EA;margin:0 0 6px 0;">It was tried %d times; every attempt stopped, and no further attempt will be made automatically.</p>`, len(f.Attempts))
	inner.WriteString(`<p style="font-size:14px;line-height:21px;color:#C2B5EA;margin:0 0 6px 0;">What was reviewed: <span style="color:#FFFFFF;">` + esc(f.TitleLine) + `</span></p>`)
	if f.SourceLine != "" {
		inner.WriteString(`<p style="font-size:14px;line-height:21px;color:#C2B5EA;margin:0 0 6px 0;">Source: <span style="color:#FFFFFF;">` + esc(f.SourceLine) + `</span></p>`)
	}
	meta := "Run id: " + esc(f.RunID)
	if f.Mode != "" {
		meta += " &middot; Mode: " + esc(f.Mode)
	}
	if f.Profile != "" {
		meta += " &middot; Profile: " + esc(f.Profile)
	}
	if f.JudgeRoute != "" {
		meta += " &middot; Judge route: " + esc(f.JudgeRoute)
	}
	if f.Model != "" {
		meta += " &middot; Model: " + esc(f.Model)
	}
	inner.WriteString(`<p style="font-size:13px;line-height:20px;color:#C2B5EA;margin:0 0 6px 0;">` + meta + `</p>`)
	for _, att := range f.Attempts {
		fmt.Fprintf(&inner, `<p style="font-size:15px;line-height:22px;color:#FF5DA2;font-weight:bold;margin:14px 0 4px 0;">Attempt %d: stopped at the %s stage</p>`, att.Number, esc(att.Stage))
		inner.WriteString(`<p style="font-size:13.5px;line-height:20px;color:#C2B5EA;margin:0 0 4px 0;">When: <span style="color:#FFFFFF;">` + esc(failureWhen(att.StartedAt)) + ` to ` + esc(failureWhen(att.EndedAt)) + `</span></p>`)
		inner.WriteString(`<p style="font-size:13.5px;line-height:20px;color:#C2B5EA;margin:0 0 4px 0;">What happened: <span style="color:#FFFFFF;">` + esc(att.Reason) + `</span></p>`)
		if att.JudgeRoute != "" || att.Model != "" {
			inner.WriteString(`<p style="font-size:13.5px;line-height:20px;color:#C2B5EA;margin:0 0 4px 0;">Judge: route ` + esc(att.JudgeRoute) + `, model ` + esc(att.Model) + `</p>`)
		}
		fmt.Fprintf(&inner, `<p style="font-size:13.5px;line-height:20px;color:#C2B5EA;margin:0 0 4px 0;">Tokens: %d in, %d out</p>`, att.InputTokens, att.OutputTokens)
		if att.Error != "" {
			inner.WriteString(`<p style="font-size:13px;line-height:19px;color:#FFD23F;margin:0 0 4px 0;">Error: ` + esc(att.Error) + `</p>`)
		}
		if att.ErrorTypes != "" {
			inner.WriteString(`<p style="font-size:13px;line-height:19px;color:#C2B5EA;margin:0 0 4px 0;">Error types: ` + esc(att.ErrorTypes) + `</p>`)
		}
	}
	if len(f.Stages) > 0 {
		inner.WriteString(`<p style="font-size:14px;line-height:21px;color:#FFFFFF;margin:14px 0 4px 0;">Stage board when the last attempt stopped:</p>`)
		for _, s := range f.Stages {
			line := s.ID + ": " + s.Status
			if s.Detail != "" {
				line += " (" + s.Detail + ")"
			}
			inner.WriteString(`<p style="font-size:13px;line-height:19px;color:#C2B5EA;margin:0 0 3px 0;">` + esc(line) + `</p>`)
		}
	}
	fmt.Fprintf(&inner, `<p style="font-size:13.5px;line-height:20px;color:#FFFFFF;margin:12px 0 4px 0;">Total tokens across all attempts: %d in, %d out.</p>`, f.InputTokens, f.OutputTokens)
	if f.Note != "" {
		inner.WriteString(`<p style="font-size:13.5px;line-height:20px;color:#FFD23F;margin:0 0 4px 0;">` + esc(f.Note) + `</p>`)
	}
	inner.WriteString(`<p style="font-size:13.5px;line-height:20px;color:#C2B5EA;margin:0 0 6px 0;">Nothing was scored.</p>`)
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
<a href="%s" style="display:inline-block;background-color:#FF5DA2;color:#1B1035;font-size:16px;font-weight:bold;text-decoration:none;padding:13px 30px;border-radius:999px;">See the run</a>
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
`, inner.String(), esc(f.RunURL))
}
