//! Module 30-provider-chatgpt: the ChatGPT subscription
//! provider (parity KG7).
//!
//! This crate owns everything about a ChatGPT plan
//! account that can be decided without a socket:
//!
//! - `protocol`: endpoint constants, the authorize URL,
//!   loopback callback validation, trusted URL checks,
//!   and error text.
//! - `idtoken`: OIDC ID token verification, signature
//!   and claims.
//! - `store`: the account store and registrations.
//! - `credentials`: merging a token response under a
//!   verified identity.
//! - `refresh`: the access token refresh decision.
//! - `models`: the plan model catalog parser.
//! - `thinking`: documented reasoning efforts.
//! - `body`: the Responses request body shaping.
//! - `terminal`: completed response tool call checks.
//! - `discover`: newer model candidates.
//!
//! Secret handling, stated once for the whole crate:
//! access, refresh, and ID tokens live only inside a
//! [`store::Registration`]. No function in this crate
//! prints, logs, or formats a token value; the store's
//! Debug is hand-written to carry the client id and the
//! connected flag only. Diagnostics at the app-core seam
//! carry event names and counts, never content.

mod body;
mod credentials;
mod discover;
mod idtoken;
mod models;
mod protocol;
mod refresh;
mod store;
mod terminal;
mod thinking;

pub use body::{shape_body, BodyInputs};
pub use credentials::{error_code, inherited_identity, merge_credentials, Identity};
pub use discover::{candidates, result_text, verified, CHECK_PROMPT};
pub use idtoken::{validate_id_token, validate_id_token_with_jwks, JwksSource, VerifiedIdentity};
pub use models::{merge_catalog, parse_models, ModelEntry};
pub use protocol::{
    authorize_url, callback, challenge, constant_time_eq, error_status, is_provider, provider_id,
    random_token, request_error, trusted_auth_url, Config, DYNAMIC_CLIENT_ID, NAMESPACE_DEFAULT,
    PLAN_SCOPE, PROVIDER_PREFIX, PROVIDER_TYPE, USAGE_LIMIT_CODE,
};
pub use refresh::{access_decision, oauth_error_text, wipes_tokens, AccessDecision};
pub use store::{Account, Registration, Store};
pub use terminal::{mid_stream_namespace_ok, validate_terminal, TerminalCheck};
pub use thinking::{effort_for, levels_for};
