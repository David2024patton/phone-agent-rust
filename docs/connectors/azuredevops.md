# Azure DevOps connector: the case

Crate: `core/23-connector-azuredevops` (package
`pa-connector-azuredevops`). Stage: v0.17.0, Phase 12. Shape
copied from the GitHub connector (Phase 11): same contract,
same plain-words health report, same read-tools-as-text
shape, with an `Http` trait seam so the crate does no network
work itself.

## What it connects

One Azure DevOps organization on Azure DevOps Services
(`https://dev.azure.com/{org}` by default; the base URL is a
setting, so a self-hosted Azure DevOps Server works too). It
reads repositories, files, work items, pull requests, and
pipelines. Every call carries `?api-version={version}` and
authenticates with the personal access token.

## Read tools

Eight read tools, no write tools:

| Tool | What it returns |
| --- | --- |
| `azure_list_repos` | Repositories in the organization, with project name and default branch. |
| `azure_list_files` | Files and folders at a path in a repository (path defaults to the root, one level deep). |
| `azure_read_file` | One file's text, truncated past the named limit. |
| `azure_list_issues` | The 30 most recently changed work items in a project. |
| `azure_read_issue` | One work item: title, state, type, and its description with the HTML stripped out. |
| `azure_list_pull_requests` | Pull requests across the organization, with status, repository, and creator. |
| `azure_read_pull_request` | One pull request, with its branches and description. |
| `azure_list_pipelines` | Pipelines in a project, with their folders. |

Azure DevOps calls issues work items. The issue tool names
keep the word "issues" so the model can find them; the tool
descriptions and output say "work items". Listing work items
is a two-step call under the hood: a WIQL query (the one POST
in the crate, and it only reads) returns up to 30 ids, then
one batch call reads their titles, states, and types.

## Auth: personal access token only

The user creates a personal access token (PAT) in Azure
DevOps, choosing its scopes and expiry on that page, and
pastes it into the app. The token goes to the KeyVault; the
organization name is a plain settings preference, not a
secret. Calls authenticate with HTTP Basic,
`base64(":" + pat)`: empty user name, token as password.

Because the scopes are picked when the token is created and
the API never reports them back, `AuthState::SignedIn`
carries the token owner's display name (from
`GET /_apis/connectionData`, the health check) as its login
and an empty scopes vec. That is deliberate, not a gap.

The device code flow is NOT built. Microsoft offers one on
the identity side, but whether it works depends on the
tenant's conditional access policies, which the app cannot
see or fix. Building a sign-in that silently fails for whole
tenants is worse than one clear door, so the PAT is the only
door in this stage. If a later stage revisits it, it starts
from that policy problem, not from the happy path.

The token never appears in tool output, health reports, or
error text. Tests pin that.

## Context cost

The family token estimate is 1200 tokens
(`azuredevops_family_token_estimate`): eight read tools with
schemas at roughly 150 tokens per tool. Tool replies are
compact plain text with named caps (30 items per list, 8000
characters per file, 2000 per description), so a busy
organization cannot flood the conversation.
