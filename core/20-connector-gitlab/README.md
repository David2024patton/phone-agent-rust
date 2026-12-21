# 20-connector-gitlab

GitLab connector for AlphaAide: the connector contract, the
OAuth device flow client logic, and the read-only GitLab tools.

This crate does no network work itself. Callers pass in an
`Http` implementation and the values they hold (client id,
scopes, instance base URL, token), so nothing about an account
or a server is wired into the code. There are no write tools
here: every tool in this crate only reads.
