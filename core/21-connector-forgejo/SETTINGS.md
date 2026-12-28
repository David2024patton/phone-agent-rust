# Forgejo connector settings

Named settings for the Forgejo / Gitea / Codeberg connector
(crate `core/21-connector-forgejo`). Every value the
connector needs lives here as a named setting; nothing is
hard coded in the crate. The shell reads these from
pa-config and hands the values in as parameters.

| Setting | Type | Default | What it does |
| --- | --- | --- | --- |
| `forgejo_enabled` | bool | `true` | Turns the whole Forgejo family connector on or off. Off means no Forgejo tools are offered and no sign-in is attempted. |
| `forgejo_instance_url` | String | `"https://codeberg.org"` | The instance address. Codeberg, any Gitea server, and any Forgejo server all work by changing only this address. The API root is this address plus `/api/v1`. |
| `forgejo_client_id` | String | `""` (empty) | The OAuth application id for the PKCE sign-in. A user registers an OAuth app on their own instance and pastes its id here. Empty means the browser sign-in cannot start; the personal token door still works. No id is ever invented or shipped in the app. |
| `forgejo_redirect_uri` | String | `"alphaaide://oauth"` | The address the instance sends the browser back to after the user approves the sign-in. Must match the redirect address on the OAuth app registered on the instance. |
| `forgejo_request_timeout_ms` | u64 | `20000` | How long one call to the instance may run before the shell gives up on it. |
| `forgejo_family_token_estimate` | u64 | `1200` | Rough context cost, in tokens, of offering this family's tool definitions to the model. Used by the shell when it weighs which families to offer. |

Notes:

- There is no scopes setting. Forgejo, Gitea, and Codeberg
  have no OAuth scopes, so there is nothing to configure.
- There is no API base setting separate from the instance
  address: the API root is always the instance address plus
  `/api/v1`, which is how this family lays out its API.
- The token is not a setting. The shell stores it in the
  KeyVault after either sign-in door completes.
