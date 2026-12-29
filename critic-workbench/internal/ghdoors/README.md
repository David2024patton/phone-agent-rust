# internal/ghdoors

GitHub App HTTP doors: the webhook receiver, install flow, and pending pull request result filing. Handlers are methods on the family Service behind its Host interface.

## Public surface

Types: `Host`, `Service`.

Functions and methods: `AssembleReport`, `DefaultCoverageLoginFallback`, `FileRunReport`, `FileRunResults`, `GHInstallGetForWebhook`, `HandleBindGitHubInstallation`, `HandleBindResultsInstallation`, `HandleDeleteGitHubInstallation`, `HandleDeleteResultsInstallation`, `HandleGetResultsInstallation`, `HandleGitHubWebhook`, `HandleGitHubWebhookUnverified`, `HandleListGitHubInstallations`, `New`, `PostReviewForPending`, `PostReviewForPendingRun`, `ReconcileInstallation`, `RecordWebhookPRPush`, `ResultsIndexLine`.

Constants and variables: `GHReviewAPIBase`, `GHReviewClientFor`, `GHReviewRepoCovered`, `ResultsAPIBase`.

## Neighbors

Imports: `internal/auth`, `internal/config`, `internal/diag`, `internal/export`, `internal/ghapp`, `internal/ghinstall`, `internal/ghreview`, `internal/ghwrite`, `internal/prpending`, `internal/store`, `internal/webapi`.
