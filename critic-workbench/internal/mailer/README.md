# internal/mailer

Delivers sign-in codes for the workbench's
email-code sign-in (David's no-passwords rule, 2026-10-30: people
sign in with an email address and a 6 digit code, never a
password).

Mailer is the seam. Production uses the SMTP implementation
below (standard library net/smtp only). Any environment without
SMTP configured gets LogMailer, which writes the code to the
server diag log only: never to an HTTP response, never to a
client. Since Lane 6 item 10 (Critic 9, 2026-12-07) the
LogMailer writes the code ONLY when the deployment has
explicitly allowed code logging (Config.AllowLogCodes,
CRITIC_ALLOW_LOG_CODES=1); otherwise it refuses, because a
sign-in code in a log file is a credential in a log file.
The raw code leaves this package only through a Mailer.

## Public surface

Types: `Config`, `FailureAttempt`, `FailureEmail`, `FailureStageLine`, `LogMailer`, `Mailer`, `Prober`, `ResultEmail`, `ResultTopFinding`, `SMTPMailer`.

Functions and methods: `Host`, `New`, `Probe`, `RenderCodeEmail`, `RenderFailureEmail`, `RenderResultEmail`, `Send`, `SendCode`.

Constants and variables: `KindLogFallback`, `KindSMTP`.

## Neighbors

Imports: `internal/diag`.
