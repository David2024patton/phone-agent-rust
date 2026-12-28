# 08-tools-chat

The chat tools family (TOOL_FAMILY = "chat_tools"): twelve
tools in one crate, one file per tool, one contract table in
contract.rs.

Read only: calculate (hand written arithmetic evaluator),
datetime (hand written date math), render_html (allowlist
HTML sanitizer). Network read: read_url and web_search, both
behind the url_guard address check (public addresses only,
every redirect rechecked, host allowlist). Draft intent:
draft_email and draft_sms open the phone apps unsent. Phone
read: get_time. World acting: set_alarm, set_reminder,
open_app (off by default). Sensitive: get_location, rounded
coarse by default (off by default).

The crate is transport free: serde and serde_json only, no
01-config dependency. The shell passes a ToolsConfig in and
owns the real transport and Android intents behind the Net
and IntentHost traits. grammar.rs builds the GBNF tool call
envelope for the local brain and parses replies against it.

examples/live_proof.rs runs read_url and web_search against
the live web through a ureq backed Net (dev-dependency).
