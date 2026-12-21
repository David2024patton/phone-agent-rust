# Settings: 23-connector-azuredevops

Every value this connector needs is a named setting, never a
literal wired into the code. The caller reads these from
pa-config and passes them in. This file is the crate's own
record of its settings; it does not add them to pa-config
(that wiring is a separate stage).

| Setting | Type | Default | What it does |
| --- | --- | --- | --- |
| `azuredevops_enabled` | bool | `true` | Switch for the whole Azure DevOps connector. Off means its tools are not offered. |
| `azuredevops_base_url` | String | `"https://dev.azure.com"` | The Azure DevOps base URL. Point it at a self-hosted Azure DevOps Server to use that instead. |
| `azuredevops_org` | String | `""` (empty) | The organization name. The user types their own organization name here. The effective base for every call is `{azuredevops_base_url}/{azuredevops_org}`. Empty means no organization yet, and calls will fail until it is set. |
| `azuredevops_api_version` | String | `"7.1"` | The API version sent as `api-version` on every call. |
| `azuredevops_request_timeout_ms` | u64 | `20000` | HTTP timeout for one Azure DevOps request, in milliseconds. Read by the app shell's transport, not by this crate. |
| `azuredevops_family_token_estimate` | u64 | `1200` | The context-budget estimate charged when the Azure DevOps tool family is loaded, in tokens. Arithmetic: eight read tools with schemas, at roughly 150 tokens per tool, is 8 * 150 = 1200 tokens. |

## Where the token lives

The personal access token is NOT a setting and never appears
in this list. The organization name is a plain preference
and lives with the other settings. The token is a secret: it
goes to the KeyVault, and the app hands it to this crate per
call as the HTTP Basic password (with an empty user name).
The token never appears in tool output, health reports, or
error text.
