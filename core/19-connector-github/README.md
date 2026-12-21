# 19-connector-github

GitHub connector for AlphaAide: the connector contract, the
OAuth device flow client logic, the read-only GitHub tools,
and the GitHub write tools behind approvals.

This crate does no network work itself. Callers pass in an
`Http` implementation and the values they hold (client id,
scopes, API base, token), so nothing about an account or a
server is wired into the code. The read tools only read. The
write tools (prepare a pull request, push it, open it,
comment on an issue) are offered only when the caller passes
writes enabled (the `github_write_tools_enabled` setting),
and every write executor runs only with a matching approval
record from pa-approvals: no approval record, no write. The
case doc is docs/connectors/github.md in the repo root.
