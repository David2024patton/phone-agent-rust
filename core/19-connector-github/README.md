# 19-connector-github

GitHub connector for AlphaAide: the connector contract, the
OAuth device flow client logic, and the read-only GitHub tools.

This crate does no network work itself. Callers pass in an
`Http` implementation and the values they hold (client id,
scopes, API base, token), so nothing about an account or a
server is wired into the code. There are no write tools here:
every tool in this crate only reads.
