//! The small GraphQL helpers every SourceHut call shares.
//!
//! SourceHut's APIs are GraphQL: one POST of a JSON body
//! holding a `query` string, with the token sent as a bearer
//! token. Replies carry their data under `data`.
//!
//! GraphQL errors do not arrive as HTTP failures. They arrive
//! as HTTP 200 with an `errors` array in the body, so this
//! file checks that array on every reply and surfaces the
//! first error message in plain words. A reply with errors is
//! never treated as data.

use serde_json::{json, Value};

use crate::errors::plain_http_error;
use crate::http::Http;

/// The identity query, run against the meta service. It is
/// both the health check and the profile read tool.
pub const PROFILE_QUERY: &str = "{ me { id canonicalName } }";

/// The repository list query, run against the git service.
pub const REPOS_QUERY: &str = "{ me { repositories { results { name description visibility } } } }";

/// POST one GraphQL query and return the value under `data`.
///
/// Every failure, transport, unreadable reply, or GraphQL
/// errors array, comes back as a plain-words message.
pub(crate) fn post_query(
    http: &dyn Http,
    url: &str,
    token: &str,
    query: &str,
) -> Result<Value, String> {
    let body = json!({ "query": query }).to_string();
    let reply = http
        .post_json(url, Some(token), &body)
        .map_err(|err| plain_http_error(&err))?;
    let value: Value = serde_json::from_str(&reply)
        .map_err(|_| "SourceHut sent a reply that could not be read.".to_string())?;
    if let Some(message) = first_graphql_error(&value) {
        return Err(format!("SourceHut reported a problem: {message}"));
    }
    match value.get("data") {
        Some(data) => Ok(data.clone()),
        None => Err("SourceHut's reply did not include any data.".to_string()),
    }
}

/// The message of the first entry in a reply's GraphQL
/// `errors` array, when the array is present and not empty.
fn first_graphql_error(value: &Value) -> Option<String> {
    let errors = value.get("errors")?.as_array()?;
    let first = errors.first()?;
    match first.get("message").and_then(Value::as_str) {
        Some(message) if !message.trim().is_empty() => Some(message.trim().to_string()),
        _ => Some("the request was not accepted.".to_string()),
    }
}
