# Settings: 24-connector-sourcehut

Every value this connector needs is a named setting, never a
literal wired into the code. The caller reads these from the
app settings and hands them in as parameters. This file is
the crate's own record of its settings until the wiring stage
adds them to 01-config.

| Setting | Type | Default | What it does |
| --- | --- | --- | --- |
| `sourcehut_enabled` | bool | `true` | Turns the whole SourceHut connector on or off. Set it to `false` to opt out. |
| `sourcehut_meta_url` | String | `"https://meta.sr.ht/query"` | The GraphQL address of the SourceHut meta service. The identity and health query runs here. |
| `sourcehut_git_url` | String | `"https://git.sr.ht/query"` | The GraphQL address of the SourceHut git service. The repository list query runs here. |
| `sourcehut_request_timeout_ms` | integer | `20000` | How long one SourceHut call may take before the transport gives up, in milliseconds. The crate does no network work itself; the app shell's transport reads this. |
| `sourcehut_family_token_estimate` | integer | `300` | The context cost estimate for this tool family, in tokens. It is what the tool registry budgets for having the two SourceHut read tools on offer. |

The personal access token is not a setting. It is a
credential: the user creates it in the OAuth settings on
meta.sr.ht, and it lives in the app's token storage, never in
a settings file, a log, or any tool output.
