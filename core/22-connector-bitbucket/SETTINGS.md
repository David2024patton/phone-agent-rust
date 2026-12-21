# Bitbucket connector settings

These are the named settings for the Bitbucket connector. No
value is hard coded in the crate: the app shell reads these
from the settings surface and hands them in as parameters.

| Setting | Type | Default | What it does |
| --- | --- | --- | --- |
| `bitbucket_enabled` | bool | `true` | The master switch for the whole Bitbucket connector. When off, no Bitbucket sign-in or Bitbucket tool is offered. Set it to `false` in the settings file to opt out. |
| `bitbucket_api_base` | String | `https://api.bitbucket.org/2.0` | Base URL for Bitbucket API requests. Editable so the connector can be pointed at another compatible endpoint. |
| `bitbucket_request_timeout_ms` | number | `20000` | HTTP timeout for one Bitbucket request, in milliseconds. |
| `bitbucket_family_token_estimate` | number | `1200` | The context-budget estimate charged when the Bitbucket tool family is loaded, in tokens. Arithmetic: eight read tools with schemas, at roughly 150 tokens per tool, is 8 * 150 = 1200 tokens. |

## Where the sign-in values live

The sign-in is a pair, and the two halves are stored apart on
purpose:

- The account **email** is plain account data. The app shell
  stores it as a plain preference, the same way it stores the
  GitHub login. It is not a secret.
- The **API token** is a secret. It goes to the KeyVault and
  nowhere else: not in the settings file, not in preferences,
  and never in logs, tool output, or error text.

The crate receives both values as parameters for the calls it
makes and keeps neither after the work is done.
