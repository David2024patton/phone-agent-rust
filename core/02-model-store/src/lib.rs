//! Module 02-model-store: Catalog of downloaded models, the pre-load fit estimator, per-model settings, and device rules as data (docs/hardware feeds this module).
//!
//! Port of the Java model logic: `ModelCatalog.java` (the catalog
//! and its size text), `ModelRef.java` (the shipped model's URL,
//! file name, and byte count, which the catalog's Powerful entry
//! reuses), and the fit, chooser, and selection logic in
//! `MainActivity.java` (the comfort and tight fit checks, the
//! recommended pick, and `resolveSelection`). Fit thresholds come
//! from pa-config, never from literals here.

mod catalog;
mod fit;
mod hub;
mod pairing;
pub mod safetensors;
mod selection;

pub use catalog::{catalog, library_extras, size_text, Companion, Entry};
pub use fit::{classify, classify_entry, recommended, Fit};
pub use hub::{
    build_url, compact_count, device_supported, dtype_bytes, error_for_status,
    parse_parameter_count, parse_response, too_large_error, HubFormat, HubModel, HubSort,
};
pub use pairing::{companion_for, is_companion};
pub use selection::{by_file_name, resolve_selection};
