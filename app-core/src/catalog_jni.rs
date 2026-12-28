//! The model catalog `Core` JNI exports: the native
//! catalog methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java`.
//!
//! Every export is a thin wire like the ones in
//! `crate::provider_jni`: gather the arguments, call
//! pa-cloud-brain's catalog (module 16-cloud-brain, which
//! owns the behavior), and hand the result back as JSON or
//! a plain number. No catalog logic lives here.
//!
//! The serving catalog lives in the catalog slot in
//! `crate::state`: a cache load that parses replaces it,
//! a load that does not parse leaves it alone, and until
//! any load lands the bundled snapshot serves (the state
//! helpers lazy-load it on first use).

use jni::objects::{JClass, JString};
use jni::sys::{jdouble, jint, jlong};
use jni::JNIEnv;
use pa_cloud_brain::Catalog;

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::state;

/// One model's facts as the JSON object the shell reads:
/// the window and output cap (0 when unknown), the three
/// capability flags, and the per-million-token prices
/// (null when the catalog does not price the model).
fn facts_json(facts: &pa_cloud_brain::ModelFacts) -> serde_json::Value {
    serde_json::json!({
        "window": facts.window,
        "maxOutput": facts.max_output,
        "reasoning": facts.reasoning,
        "toolCall": facts.tool_call,
        "vision": facts.vision,
        "inputPrice": facts.input_price,
        "outputPrice": facts.output_price,
    })
}

/// `nativeCatalogConfigJson()`: the catalog fetch settings
/// from Settings as `{"url":..,"refreshIntervalHours":..,
/// "fetchTimeoutMs":..,"snapshotDate":".."}`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCatalogConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let s = state::settings_or_default();
    let json = serde_json::json!({
        "url": s.catalog_url,
        "refreshIntervalHours": s.catalog_refresh_interval_hours,
        "fetchTimeoutMs": s.catalog_fetch_timeout_ms,
        "snapshotDate": s.catalog_snapshot_date,
    })
    .to_string();
    string_to_jstring(&mut env, &json)
}

/// `nativeCatalogLoad(String cacheJson)`: parse a fetched
/// models.dev catalog body and install it as the serving
/// catalog; returns the installed model count. Junk JSON
/// returns -1 and keeps whatever catalog was serving.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCatalogLoad<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    cache_json: JString<'local>,
) -> jint {
    let text = jstring_to_string(&mut env, &cache_json);
    match Catalog::from_models_dev_json(&text) {
        Some(catalog) => {
            let count = catalog.model_count();
            state::install_catalog(catalog);
            jint::try_from(count).unwrap_or(jint::MAX)
        }
        None => {
            state::diag_log(
                "catalog: cache JSON did not parse, keeping the catalog already serving",
            );
            -1
        }
    }
}

/// `nativeCatalogLookup(String providerKey, String
/// modelId)`: one model's facts as `{"found":true,..}` in
/// the facts shape, or `{"found":false}` when the serving
/// catalog does not carry the model.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCatalogLookup<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    provider_key: JString<'local>,
    model_id: JString<'local>,
) -> JString<'local> {
    let provider = jstring_to_string(&mut env, &provider_key);
    let model = jstring_to_string(&mut env, &model_id);
    let json = state::with_catalog(|catalog| match catalog.lookup(&provider, &model) {
        Some(facts) => {
            let mut value = facts_json(&facts);
            value["found"] = serde_json::Value::Bool(true);
            value.to_string()
        }
        None => {
            // Phase 14 step 1: the server provider's models
            // size from the server shelf when the models.dev
            // catalog carries no entry for them, through
            // this same lookup surface.
            if provider == pa_cloud_brain::SERVER_PRESET_ID {
                if let Some(facts) = pa_cloud_brain::server_shelf_facts(&model) {
                    state::diag_log(
                        "catalog: server model sized from the server shelf (catalog has no entry)",
                    );
                    let mut value = facts_json(&facts);
                    value["found"] = serde_json::Value::Bool(true);
                    return value.to_string();
                }
            }
            "{\"found\":false}".to_string()
        }
    });
    string_to_jstring(&mut env, &json)
}

/// `nativeCatalogSearch(String query, int limit)`: the
/// serving catalog's matches as a JSON array of
/// `{"providerId","providerName","modelId","modelName"}`
/// rows carrying the facts shape beside the names.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCatalogSearch<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    query: JString<'local>,
    limit: jint,
) -> JString<'local> {
    let query_text = jstring_to_string(&mut env, &query);
    let cap = limit.max(0) as usize;
    let json = state::with_catalog(|catalog| {
        let mut hits: Vec<serde_json::Value> = catalog
            .search(&query_text, cap)
            .iter()
            .map(|hit| {
                let mut value = facts_json(&hit.facts);
                value["providerId"] = serde_json::Value::String(hit.provider_id.clone());
                value["providerName"] = serde_json::Value::String(hit.provider_name.clone());
                value["modelId"] = serde_json::Value::String(hit.model_id.clone());
                value["modelName"] = serde_json::Value::String(hit.model_name.clone());
                value
            })
            .collect();
        // Phase 14 step 1: the server shelf lists through
        // this same search, under the server provider, in
        // the room the catalog hits left.
        if hits.len() < cap {
            for hit in pa_cloud_brain::server_shelf_hits(&query_text, cap - hits.len()) {
                let mut value = facts_json(&hit.facts);
                value["providerId"] = serde_json::Value::String(hit.provider_id.clone());
                value["providerName"] = serde_json::Value::String(hit.provider_name.clone());
                value["modelId"] = serde_json::Value::String(hit.model_id.clone());
                value["modelName"] = serde_json::Value::String(hit.model_name.clone());
                hits.push(value);
            }
        }
        serde_json::Value::Array(hits).to_string()
    });
    string_to_jstring(&mut env, &json)
}

/// `nativeCatalogEstimate(String providerKey, String
/// modelId, long inputTokens, long outputTokens)`: the
/// estimated cost in USD of one call at those token
/// counts, or -1.0 when the catalog cannot price it.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeCatalogEstimate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    provider_key: JString<'local>,
    model_id: JString<'local>,
    input_tokens: jlong,
    output_tokens: jlong,
) -> jdouble {
    let provider = jstring_to_string(&mut env, &provider_key);
    let model = jstring_to_string(&mut env, &model_id);
    let in_tok = input_tokens.max(0) as u64;
    let out_tok = output_tokens.max(0) as u64;
    state::with_catalog(|catalog| {
        catalog
            .estimate_cost_usd(&provider, &model, in_tok, out_tok)
            .unwrap_or(-1.0)
    })
}
