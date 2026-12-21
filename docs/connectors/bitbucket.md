# Bitbucket connector: the case

## What it connects

AlphaAide to the user's Bitbucket Cloud account, through the
Bitbucket 2.0 API at `https://api.bitbucket.org/2.0`. The
connector crate is `core/22-connector-bitbucket`
(`pa-connector-bitbucket`). It does no network work itself:
the app shell owns the HTTP stack and passes it in through
the crate's `Http` seam, the same shape as the GitHub
connector.

## Read tools

Eight tools, all read-only. There are no write tools in this
stage, by design.

| Tool | What it does |
| --- | --- |
| `bitbucket_list_repos` | List the repositories the account is a member of. |
| `bitbucket_list_files` | List files and folders at a path in a repo, at a revision (default `main`). |
| `bitbucket_read_file` | Read one file. The API returns the file's raw text, and the tool returns it as text. |
| `bitbucket_list_issues` | List a repo's issues. A repo with its tracker off gets a plain answer saying so, never a faked empty list. |
| `bitbucket_read_issue` | Read one issue by id. |
| `bitbucket_list_pull_requests` | List open pull requests. |
| `bitbucket_read_pull_request` | Read one pull request by id. |
| `bitbucket_list_pipelines` | List recent pipeline runs. A repo with pipelines off gets a plain answer saying so. |

Health is `GET /user`: the check is healthy when Bitbucket
answers with the account's display name.

## Auth: a token door, on purpose

Sign-in is an Atlassian API token plus the account email,
and that is the only door. There is no OAuth flow in this
connector.

Why: Bitbucket's OAuth consumer flow needs the consumer
secret to complete. Putting that secret inside the app would
ship a service secret in an app anyone can take apart, and a
secret that ships is not a secret. This app does not carry
service secrets, so the OAuth door is closed by design, not
by oversight.

The token door needs no secret in the app. The user creates
an API token in their own Atlassian account, at the Atlassian
account API tokens page (Atlassian account settings, Security,
API tokens; the Bitbucket connect screen in the app says the
same). They paste the token into the app with their account
email. Calls then authenticate with HTTP Basic:
`base64(email + ":" + token)`.

Storage split: the email is plain account data, stored as a
preference like the GitHub login. The token is a secret and
goes to the KeyVault only. Neither the token nor the Basic
header value ever appears in tool output, logs, or errors.

One consequence of the shape: token scopes live on the token
itself, set by the user in Atlassian, and the API does not
report them back. The connector's signed-in state therefore
carries the account display name and an empty scopes list.
That is documented in the crate's contract, not hidden.

## Context cost

The Bitbucket tool family charges an estimated 1200 tokens
of context when loaded (`bitbucket_family_token_estimate`):
eight read tools with schemas at roughly 150 tokens each.
Tool replies are compact plain text, capped per call: one
page of 30 per list, file text cut at 8000 characters, issue
and pull request bodies at 2000, each cut marked in plain
words.
