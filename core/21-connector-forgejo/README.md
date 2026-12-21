# 21-connector-forgejo

Forgejo, Gitea, and Codeberg connector for AlphaAide: the
connector contract, the OAuth authorization code flow with
PKCE, the personal token door, and the read-only tools.

One connector serves the whole family because all three run
the same API. Which server it talks to is the instance
address setting, never a value wired into the code.

This crate does no network work itself. Callers pass in an
`Http` implementation and the values they hold (instance
address, client id, redirect address, token), so nothing
about an account or a server is wired into the code. There
are no write tools here: every tool in this crate only reads.
