# GitLab connector: the case (Phase 12, step 1)

Status: step 1 of Phase 12 (the GitLab stage, app version
0.17.0). The connector crate
`core/20-connector-gitlab` (package `pa-connector-gitlab`)
is built and tested standalone. Wiring it into the app
(config settings, shell transport, sign-in screen) is the
later integration step, owned by the coordinator.

## What it connects

GitLab, meaning gitlab.com out of the box, or any
self-hosted GitLab instance by changing the one named
setting `gitlab_base_url`. Sign-in proves the account, and
the read tools let the agent look at the user's own
projects, files, issues, merge requests, and pipelines
without leaving the chat.

The crate does no network work itself, same as the GitHub
connector: it presents the shared connector contract
(identity, `AuthState`, a plain-words `HealthReport`), an
`Http` trait seam the app shell implements, read tools that
answer in compact plain text, and `NOT_CONNECTED_TEXT` as
the signed-out answer.

## The tools: all reads, no writes

Eight tools, all of them reads. No write tool exists in
this connector, and none is planned for this stage; writes
stay out until a later approved stage with approvals in
front of them.

| Tool | What it reads |
| --- | --- |
| `gitlab_list_repos` | The projects the user is a member of, with each project's path and default branch. |
| `gitlab_list_files` | The file and folder listing at a path in a project, on a chosen branch or the default. |
| `gitlab_read_file` | One file's text, from GitLab's raw file endpoint. |
| `gitlab_list_issues` | The open issues in a project. |
| `gitlab_read_issue` | One issue by its number inside the project (its iid). |
| `gitlab_list_merge_requests` | The open merge requests in a project. |
| `gitlab_read_merge_request` | One merge request by its iid, with its source and target branches. |
| `gitlab_list_pipelines` | The project's recent pipelines, with branch and status. |

Names follow the GitHub connector's repo-parallel shape,
while the calls underneath use GitLab project semantics:
the `project` argument is a path with namespace (for
example `group/project`) or a numeric project id, and it
goes into the URL percent-encoded.

## What auth it needs

OAuth device authorization grant, the same sign-in shape
as GitHub: the app asks for a device code, the user opens
the verification page, types the short code, and approves,
and the app polls the token endpoint until GitLab hands
over a token. GitLab supports this grant from version
17.1 on, which is why the scopes and endpoints target
17.1 and later.

- Endpoints, both built from `gitlab_base_url`:
  `POST {base}/oauth/authorize_device` to start, and
  `POST {base}/oauth/token` to poll.
- Scopes requested: `read_api` and `read_user`. Both are
  read-only at GitLab's side, so the token itself cannot
  write, on top of the connector having no write tools.
- Polling follows the shared poll clock: never faster
  than the named floor (5 seconds), plus 5 seconds each
  time GitLab answers `slow_down`. `authorization_pending`,
  `expired_token`, `access_denied`, and unknown error words
  all land as plain-words outcomes.
- A refresh token is stored when GitLab returns one, next
  to the access token, in the caller's token storage. The
  token never appears in any tool output or health text.
- The one value still owed: `gitlab_client_id` ships empty.
  A real OAuth application ID is being registered and
  lands before publish. Until then the connector is built
  and tested but cannot sign in against a real instance.

The full settings list (names, types, shipped defaults)
lives in `core/20-connector-gitlab/SETTINGS.md`.

## Context cost

Tool family `gitlab_read`, charged at
`gitlab_family_token_estimate` = 1200 tokens when the
family is loaded: eight read tools with schemas, at
roughly 150 tokens per tool (8 * 150 = 1200), the same
arithmetic the GitHub family uses. Tool replies are
compact plain text with named truncation limits (8000
characters of a file, 2000 characters of an issue or merge
request body), so one call cannot flood the context.
