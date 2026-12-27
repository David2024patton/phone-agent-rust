# Forgejo, Gitea, and Codeberg connector

One connector serves the whole family. Forgejo, Gitea, and
Codeberg all run the same API (the Gitea API, which Forgejo
kept), so the only difference between talking to Codeberg
and talking to a Gitea server in someone's closet is one
setting: `forgejo_instance_url`, the instance address. It
ships empty: Forgejo is self-hosted, so the instance is
the user's own and no third party instance is baked in.
Point it at any Gitea or Forgejo address and the same
code, the same tools, and the same sign-in work there.
The API root is the instance address plus `/api/v1`. The
`oauth_setup` module in the crate checks the setup before
any sign-in: missing instance, invalid instance, missing
client ID, or ready, with the registration steps for the
user's own instance.

## What it does

Read tools only, eight of them: list the signed-in user's
repositories (with each repo's default branch), list files,
read a file (contents arrive base64 encoded and are decoded
in the crate), list open issues, read an issue, list open
pull requests, read a pull request, and list workflow
(Actions) runs. Two family quirks are handled inside: the
issue list mixes pull requests in, so entries carrying a
`pull_request` field are dropped, and not every instance
offers workflow run state, so a 404 from the runs endpoint
is answered in plain words saying so, never with made-up
rows.

## Sign-in, two doors

Both doors end with a token stored by the shell in the
KeyVault. The crate itself does no network work; it builds
requests and reads replies through an `Http` seam the shell
implements.

1. Browser flow (OAuth authorization code with PKCE). The
   user registers an OAuth app on their own instance and
   pastes its client id into `forgejo_client_id` (empty by
   default; no id is invented). The app opens the instance's
   `/login/oauth/authorize` page with an S256 PKCE
   challenge, the user approves in the browser, the browser
   returns to `alphaaide://oauth` with a code, and the app
   trades code plus verifier at
   `/login/oauth/access_token`. Refresh tokens are handled
   the same way.
2. Personal token. The user makes a token on the instance
   and pastes it in. No flow code is needed; the health
   check (`GET /user`, bearer token) validates it.

## The honesty line

The shell prints this on the connect screen, word for word,
from the crate's `HONESTY_LINE` constant:

> Forgejo, Gitea, and Codeberg have no OAuth scopes. A token from them carries everything the account can do. This app builds no writing tools, and writing stays locked until the approvals stage.

That is why the read-only line matters more here than on
GitHub: there is no scoped token to lean on, so the limit
is held by building no writing tools at all.

## Context cost

Offering this family's tool definitions to the model costs
about 1,200 tokens of context (`forgejo_family_token_estimate`),
the same estimate as the GitHub family. Formatted replies
are compact plain text, capped at 8,000 characters for a
file and 2,000 for an issue or pull request body, with a
plain truncation note when a cap cuts something.
