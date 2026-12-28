# GitLab connector settings (for the coordinator, at integration)

These are the named pa-config settings the GitLab connector
needs. They are not wired into `core/01-config` yet: the
coordinator adds them at integration, next to the matching
`github_*` settings, with these names, types, and shipped
defaults. The crate itself reads none of them directly;
callers read them from pa-config and pass the values in,
exactly like the GitHub connector.

| Setting | Type | Shipped default | What it does |
| --- | --- | --- | --- |
| `gitlab_enabled` | bool | `true` | Master switch for the whole GitLab connector. `false` in the settings file is the named opt-out: no GitLab sign-in or GitLab tool is offered. |
| `gitlab_client_id` | String | `""` (empty) | The client ID of the registered GitLab OAuth application. Empty for now: a real ID is being registered and lands before publish. Never invent one. An OAuth client ID is public information, not a secret: it is printed in sign-in URLs by design. It stays editable because anyone may register their own GitLab OAuth app and point the connector at it instead. |
| `gitlab_base_url` | String | `"https://gitlab.com"` | The GitLab instance base URL. This is the only address setting: the crate builds the API base (`{base}/api/v4`) and the OAuth endpoints (`{base}/oauth/authorize_device`, `{base}/oauth/token`) from it, so a self-hosted GitLab instance works by changing this one value. |
| `gitlab_scopes` | Vec<String> | `["read_api", "read_user"]` | The scope set requested at sign-in. Both scopes are read-only at GitLab's side, and the connector builds no write tools in any case. |
| `gitlab_poll_interval_floor_seconds` | u64 | `5` | Floor on the device flow polling interval, in seconds. Polling faster than the server allows gets `slow_down`, which grows the interval by 5 seconds per reply. |
| `gitlab_device_code_lifetime_seconds` | u64 | `900` | How long a device code stays valid, in seconds: the 15 minute window the user has to enter the code. The server's own `expires_in` in the device code reply is what the flow actually runs on; this setting is the expected value, matching the GitHub connector's shape. |
| `gitlab_request_timeout_ms` | u64 | `20000` | HTTP timeout for one GitLab request, in milliseconds. |
| `gitlab_family_token_estimate` | u64 | `1200` | The context-budget estimate charged when the GitLab tool family is loaded, in tokens. Arithmetic: eight read tools with schemas, at roughly 150 tokens per tool, is 8 * 150 = 1200 tokens. |

Derived values, not settings: `gitlab_api_base` is
`{gitlab_base_url}/api/v4`, built by the crate's
`api_base` function. There are deliberately no
`gitlab_device_code_url` or `gitlab_token_url` settings
(the GitHub connector has them because GitHub's OAuth host
differs from its API host pattern); GitLab serves both OAuth
endpoints from the same instance base, so one setting
covers all three addresses.
