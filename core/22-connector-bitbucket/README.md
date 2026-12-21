# 22-connector-bitbucket

Bitbucket connector for AlphaAide: the connector contract, the
API token sign-in shape, and the read-only Bitbucket tools.

This crate does no network work itself. Callers pass in an
`Http` implementation and the values they hold (account email,
API token, API base), so nothing about an account or a server
is wired into the code. There are no write tools here: every
tool in this crate only reads.

Sign-in is a token door only. Bitbucket's OAuth consumer flow
needs the consumer secret inside the app, and this app does not
carry service secrets, so the user creates an Atlassian API
token and pastes it with their account email instead. Calls
authenticate with HTTP Basic over that pair. See
`docs/connectors/bitbucket.md` for the full case.
