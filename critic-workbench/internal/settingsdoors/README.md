# internal/settingsdoors

Settings HTTP doors: model provider settings, result recipients, and related console settings. Handlers are methods on the family Service behind its Host interface.

## Public surface

Types: `Host`, `ProviderProfileView`, `Service`.

Functions and methods: `Attach`, `GitHubAuthHeader`, `GitHubTokenFor`, `HandleGetGitHubToken`, `HandleGetMailSetting`, `HandleGetMiMoSetting`, `HandleGetProviderProfile`, `HandlePutGitHubToken`, `HandlePutMiMoSetting`, `HandlePutProviderProfile`, `HandleTestMailSetting`, `MailConfigured`, `MailProbeState`, `MiMoKey`, `New`, `ProviderView`, `RunMailProbe`, `SetStore`, `Store`.

Constants and variables: `SecretsNotConfiguredMessage`.

## Neighbors

Imports: `internal/auth`, `internal/config`, `internal/diag`, `internal/mailer`, `internal/provider`, `internal/secrets`, `internal/surrealdb`, `internal/webapi`.
