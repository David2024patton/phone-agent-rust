# internal/ghapp

Is the workbench server's GitHub App identity
(David's order, 2026-11-07, TODO T-H.12): the server holds the
app's private key in its own config, mints a short-lived app
JWT per call, exchanges it for a per-installation access token,
and fetches private repos the app is installed on. The token
exists only in this process's memory and in the Authorization
header of the fetch it was minted for. It is never persisted,
never logged, and never handed to any caller: agents
authenticate to the workbench with their own keys, and the
workbench authenticates to GitHub as the app. Two separate
layers, by design.

The app is read-only by its GitHub-side permissions (contents
read, metadata read); this package only ever issues GETs for
repo data plus the two POSTs the token exchange itself needs.

## Public surface

Types: `InstallationInfo`, `Minter`, `NotInstalledError`.

Functions and methods: `Error`, `Installation`, `InstallationID`, `IsNotInstalled`, `New`, `Repositories`, `TokenForInstallation`, `TokenForRepo`.

Constants and variables: `DefaultBaseURL`, `ErrNotFound`.

## Neighbors

Imports: `internal/diag`.
