# SourceHut connector

Crate: `core/24-connector-sourcehut` (package
`pa-connector-sourcehut`). Stage: v0.17.0, Phase 12.

## What it connects

SourceHut (sr.ht), the software forge. This connector signs
the user in with a personal access token and reads through
SourceHut's GraphQL APIs. The crate does no network work
itself: every call goes through an `Http` trait the app shell
implements, so the logic is tested with a fake and the shell
owns the real transport and the token storage.

## The two read tools, and why only two

This family is deliberately minimal. SourceHut is the
smallest forge on the connector list, and this connector
ships two read tools, not eight:

- `sourcehut_profile`: asks the meta service who the token
  belongs to and formats the answer as the canonical name
  (the shape "~name") and the account id. This is also the
  health check.
- `sourcehut_list_repos`: asks the git service for the
  repositories the account can see, with each repository's
  name, visibility, and description. An empty list answers
  plainly that the account has no git repositories visible.

That is the whole claim. SourceHut's todo tracker and
mailing lists live behind different APIs, so this connector
has no issue, ticket, or merge request tools and does not
pretend to. There are no write tools.

One GraphQL fact shapes the code: errors arrive as HTTP 200
with an `errors` array in the body. The connector surfaces
the first error message in plain words and never turns an
error reply into fake rows.

## Token auth

There is one sign-in door: a personal access token. The user
creates it in the OAuth settings on meta.sr.ht and pastes it
into the app, which stores it in its token storage. Calls
send it as a bearer token.

SourceHut personal tokens carry broad access to the account;
they do not come with a granted scope list. The signed-in
state therefore carries the canonical name as the login and
an empty scopes list, and the contract says so in writing.
The token never appears in tool output, health reports, or
logs.

## Context cost

The family token estimate is 300 tokens
(`sourcehut_family_token_estimate`). Two small tool
definitions are cheap to keep on offer, which is the other
half of why this family stays at two tools.

## Settings

See `core/24-connector-sourcehut/SETTINGS.md`:
`sourcehut_enabled`, `sourcehut_meta_url`,
`sourcehut_git_url`, `sourcehut_request_timeout_ms`, and
`sourcehut_family_token_estimate`.
