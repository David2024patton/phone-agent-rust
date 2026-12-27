//! The marketplace `Core` JNI exports (parity KG34):
//! the native methods declared in
//! `app-android/src/net/itak/phoneagent/Core.java` for
//! the marketplace surface.
//!
//! The wire is thin: the decisions live in
//! pa-marketplace (core/36-marketplace), the fetch
//! lives in the shell (it owns the network), and the
//! landing lives in the one skill store through
//! `crate::skills_jni::SkillsCore`, the same store
//! skill_manage writes to. Installing a listing saves
//! its skill through pa-skills save_user, pins it by
//! name plus source because the owner tapped Install,
//! and writes one record in the marketplace installs
//! file beside the pins file. Removing deletes the
//! skill through the same store, forgets its pin, and
//! drops the record. No second skill engine is built,
//! and installing grants no approvals and widens no
//! tool's authority: a skill's allowed-tools list
//! stays data on this road exactly as on skill_manage.
//!
//! The wire fails closed and plain: every refusal
//! answers with its reason in plain words and logs the
//! same cause on the diag channel. No listing text and
//! no bundle text ever rides a telemetry pulse; the
//! shell pulses the event names in pa-marketplace's
//! diag module only.

use std::path::PathBuf;

use jni::objects::{JClass, JString};
use jni::JNIEnv;
use pa_marketplace::{
    check_installable, entries_with_state, parse_catalog, InstallRecord, Listing, MarketplaceConfig,
};
use serde_json::{json, Value};

use crate::json_help::{jstring_to_string, string_to_jstring};
use crate::skills_jni::SkillsCore;
use crate::state;

/// The marketplace configuration from the live settings.
fn marketplace_config() -> MarketplaceConfig {
    let settings = state::settings_or_default();
    MarketplaceConfig {
        catalog_url: settings.marketplace_catalog_url.clone(),
        bundle_base_url: settings.marketplace_bundle_base_url.clone(),
        fetch_timeout_ms: settings.marketplace_fetch_timeout_ms,
        listing_cap: settings.marketplace_listing_cap as usize,
        description_max_chars: settings.marketplace_description_max_chars as usize,
    }
}

/// The installs file beside the pins file.
fn installs_path(core: &SkillsCore) -> PathBuf {
    core.pins_path
        .parent()
        .map(|dir| dir.join("marketplace-installs.json"))
        .unwrap_or_else(|| PathBuf::from("marketplace-installs.json"))
}

/// The install records on disk. A missing or unreadable
/// file is an empty record set, never an error.
fn load_records(core: &SkillsCore) -> Vec<InstallRecord> {
    std::fs::read_to_string(installs_path(core))
        .ok()
        .and_then(|text| serde_json::from_str::<Vec<InstallRecord>>(&text).ok())
        .unwrap_or_default()
}

/// Save the install records. False when the write fails.
fn save_records(core: &SkillsCore, records: &[InstallRecord]) -> bool {
    let Ok(text) = serde_json::to_string_pretty(records) else {
        return false;
    };
    std::fs::write(installs_path(core), text).is_ok()
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn parse_listing(text: &str) -> Option<Listing> {
    serde_json::from_str::<Listing>(text).ok()
}

/// `nativeMarketplaceConfigJson()`: the catalog door
/// and fetch settings as one JSON object, so the
/// surface names the door it actually uses.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMarketplaceConfigJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
) -> JString<'local> {
    let config = marketplace_config();
    let out = json!({
        "catalog_url": config.catalog_url,
        "bundle_base_url": config.bundle_base_url,
        "fetch_timeout_ms": config.fetch_timeout_ms,
        "configured": config.configured(),
    });
    string_to_jstring(&mut env, &out.to_string())
}

/// `nativeMarketplaceCatalogJson(String catalogText)`:
/// parse a fetched catalog document and answer its
/// listings with installed state resolved against the
/// install records. A malformed document answers with
/// the plain malformed line and `ok: false`.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMarketplaceCatalogJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    catalog_text: JString<'local>,
) -> JString<'local> {
    let text = jstring_to_string(&mut env, &catalog_text);
    let config = marketplace_config();
    let out = match parse_catalog(&text, &config) {
        Ok(listings) => {
            let entries = match SkillsCore::from_slot() {
                Some(core) => entries_with_state(&listings, &load_records(&core)),
                None => entries_with_state(&listings, &[]),
            };
            let values: Vec<Value> = entries
                .iter()
                .map(|entry| {
                    json!({
                        "listing": entry.listing,
                        "installed": entry.installed,
                        "installed_version": entry.installed_version,
                        "bundle_url": config.bundle_url(&entry.listing.bundle),
                    })
                })
                .collect();
            json!({ "ok": true, "entries": values })
        }
        Err(reason) => {
            state::diag_log(&format!("marketplace: catalog refused: {reason}"));
            json!({ "ok": false, "reason": reason })
        }
    };
    string_to_jstring(&mut env, &out.to_string())
}

/// `nativeMarketplaceInstallJson(String listingJson,
/// String bundleText)`: land one listing's bundle
/// through the one skill store. The bundle text is the
/// skill's SKILL.md, validated whole by save_user, the
/// skill_manage road. On success the skill is pinned
/// (name plus source) and one install record is
/// written. Every refusal answers its plain reason.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMarketplaceInstallJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    listing_json: JString<'local>,
    bundle_text: JString<'local>,
) -> JString<'local> {
    let listing_text = jstring_to_string(&mut env, &listing_json);
    let bundle = jstring_to_string(&mut env, &bundle_text);
    let out = install_inner(&listing_text, &bundle);
    string_to_jstring(&mut env, &out.to_string())
}

fn install_inner(listing_text: &str, bundle: &str) -> Value {
    let Some(listing) = parse_listing(listing_text) else {
        state::diag_log("marketplace: install refused: listing malformed");
        return json!({ "ok": false, "reason": "That listing could not be read. Nothing was installed." });
    };
    if let Err(refusal) = check_installable(&listing) {
        state::diag_log(&format!(
            "marketplace: install of {} refused: {}",
            listing.name, refusal.reason
        ));
        return json!({ "ok": false, "reason": refusal.reason });
    }
    let Some(core) = SkillsCore::from_slot() else {
        state::diag_log("marketplace: install refused: skills store not open");
        return json!({ "ok": false, "reason": "The skill store is not open yet. Open Playbooks once, then try again." });
    };
    let max_chars = core.settings.skill_user_max_chars as usize;
    let validated = match pa_skills::save_user(&core.user_root, bundle, max_chars) {
        Ok(validated) => validated,
        Err(reason) => {
            state::diag_log(&format!(
                "marketplace: install of {} refused: {reason}",
                listing.name
            ));
            return json!({ "ok": false, "reason": format!("The bundle for {} is not a readable skill: {reason} Nothing was installed.", listing.name) });
        }
    };
    if validated.name != listing.name {
        // The bundle is the truth about its own name, as
        // in the original's bundle inspection: land it
        // under the bundle's name and record that name.
        state::diag_log(&format!(
            "marketplace: listing {} carried bundle name {}",
            listing.name, validated.name
        ));
    }
    let catalog = core.catalog();
    if let Some(skill) = catalog
        .get(&validated.name)
        .filter(|skill| skill.source == pa_skills::Source::User)
    {
        let mut pins = core.pins();
        pins.approve(skill);
    }
    let mut records = load_records(&core);
    let record = InstallRecord::for_listing(
        &Listing {
            name: validated.name.clone(),
            ..listing.clone()
        },
        &marketplace_config().catalog_url,
        now_ms(),
    );
    records.retain(|r| r.identity != record.identity && r.name != record.name);
    records.push(record);
    if !save_records(&core, &records) {
        state::diag_log("marketplace: install record could not be saved");
        return json!({ "ok": false, "reason": pa_marketplace::model::INSTALL_REFUSED_LINE });
    }
    state::diag_log(&format!(
        "marketplace: installed {} from {}",
        validated.name, listing.source
    ));
    json!({ "ok": true, "name": validated.name })
}

/// `nativeMarketplaceRemoveJson(String listingJson)`:
/// take one installed listing back out through the
/// same store: delete the skill, forget its pin, drop
/// the record.
#[no_mangle]
pub extern "system" fn Java_net_itak_phoneagent_Core_nativeMarketplaceRemoveJson<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    listing_json: JString<'local>,
) -> JString<'local> {
    let listing_text = jstring_to_string(&mut env, &listing_json);
    let out = remove_inner(&listing_text);
    string_to_jstring(&mut env, &out.to_string())
}

fn remove_inner(listing_text: &str) -> Value {
    let Some(listing) = parse_listing(listing_text) else {
        return json!({ "ok": false, "reason": "That listing could not be read. Nothing was removed." });
    };
    let Some(core) = SkillsCore::from_slot() else {
        return json!({ "ok": false, "reason": "The skill store is not open yet. Open Playbooks once, then try again." });
    };
    let mut records = load_records(&core);
    let record_name = records
        .iter()
        .find(|r| r.identity == listing.identity())
        .map(|r| r.name.clone())
        .unwrap_or_else(|| listing.name.clone());
    let deleted = pa_skills::delete_user(&core.user_root, &record_name);
    let mut pins = core.pins();
    pins.forget_key(pa_skills::Source::User, &record_name);
    records.retain(|r| r.identity != listing.identity() && r.name != record_name);
    save_records(&core, &records);
    state::diag_log(&format!(
        "marketplace: removed {record_name} (folder deleted: {deleted})"
    ));
    json!({ "ok": true, "name": record_name })
}
