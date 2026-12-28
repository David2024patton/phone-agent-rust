//! The paired device registry and the Devices sheet
//! model.
//!
//! The registry is the user's own list of their own
//! computers, held as one JSON document (the store
//! shape the app-core wire persists under the app
//! files dir). It stores the device id, the display
//! name, the line door, and the connection state. It
//! never stores the pairing token: the token lives in
//! memory from the pairing outcome to the line opening
//! and nowhere else in this module.
//!
//! Connection state is real state, moved only by real
//! outcomes: pairing lands a device as `paired` (known,
//! not yet connected), the line layer's open moves it
//! to `connected`, a drop or a settled reconnect
//! failure moves it to `unreachable`. The sheet reads
//! the state; nothing in the sheet sets it.
//!
//! The sheet model is the Antigravity study shape: a
//! filter row set (All devices / Remote), a search
//! field the shell drives, device rows under the
//! active filter, the honest empty text when nothing
//! is paired, and exactly one connect row. Labels and
//! the empty text arrive from named settings through
//! [`LinkConfig`]; nothing is hard coded here.

use serde::{Deserialize, Serialize};

use crate::pairing::PairingOffer;
use crate::LinkConfig;

/// Where a device sits in the sheet's split. Every
/// paired computer is a remote device in this phase;
/// the kind field exists so the sheet's two rows are
/// data, not layout.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeviceKind {
    /// A paired computer, reached over the line.
    Remote,
}

/// A device's connection state, read from the
/// registry, never invented by a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConnectionState {
    /// Paired and known; the line is not open.
    Paired,
    /// The line is open and answering.
    Connected,
    /// The line dropped and reconnect settled as
    /// failed, or a handoff failed on a dead line.
    Unreachable,
}

impl ConnectionState {
    /// The stable state name for diag and the sheet
    /// JSON.
    pub fn name(self) -> &'static str {
        match self {
            ConnectionState::Paired => "paired",
            ConnectionState::Connected => "connected",
            ConnectionState::Unreachable => "unreachable",
        }
    }

    /// Plain words for the sheet row.
    pub fn plain(self) -> &'static str {
        match self {
            ConnectionState::Paired => "Paired",
            ConnectionState::Connected => "Connected",
            ConnectionState::Unreachable => "Unreachable",
        }
    }
}

/// One paired computer in the registry. No token
/// field exists in this shape, by design.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Device {
    /// Stable device id from the pairing payload.
    pub id: String,
    /// Display name from the pairing payload.
    pub name: String,
    /// The line door the phone opens to reach it.
    pub door: String,
    /// Remote, for every paired computer this phase.
    pub kind: DeviceKind,
    /// Real connection state.
    pub state: ConnectionState,
    /// When the device was last seen connected, in
    /// milliseconds since the epoch, or 0 when never.
    pub last_seen_ms: i64,
}

/// The registry document: the whole list, in pairing
/// order.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Registry {
    /// The paired devices.
    pub devices: Vec<Device>,
}

/// Why a registry change was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RegistryRefusal {
    /// The registry is at the named cap.
    RegistryFull,
    /// No device with that id is paired.
    UnknownDevice,
}

impl RegistryRefusal {
    /// The stable reason name for diag and pulses.
    pub fn name(self) -> &'static str {
        match self {
            RegistryRefusal::RegistryFull => "registry_full",
            RegistryRefusal::UnknownDevice => "unknown_device",
        }
    }

    /// Plain words for the user surface.
    pub fn plain(self) -> &'static str {
        match self {
            RegistryRefusal::RegistryFull => {
                "This phone already holds the most computers it can pair with. Remove one before pairing another."
            }
            RegistryRefusal::UnknownDevice => "That computer is not paired with this phone.",
        }
    }
}

impl Registry {
    /// Read a registry from its JSON store document.
    /// A missing or corrupt document reads as an empty
    /// registry plus the note, never a panic, following
    /// the house store pattern.
    pub fn from_json(text: &str) -> (Registry, Option<String>) {
        if text.trim().is_empty() {
            return (Registry::default(), None);
        }
        match serde_json::from_str::<Registry>(text) {
            Ok(registry) => (registry, None),
            Err(_) => (
                Registry::default(),
                Some("devices store was unreadable; starting with no paired computers".to_owned()),
            ),
        }
    }

    /// The JSON store document for this registry.
    pub fn to_json(&self) -> String {
        serde_json::to_string(self).unwrap_or_else(|_| "{\"devices\":[]}".to_owned())
    }

    /// Add a paired computer from a gated pairing
    /// offer. Pairing the same device again refreshes
    /// its name and door and keeps its state; it never
    /// duplicates the row.
    pub fn pair(
        &mut self,
        config: &LinkConfig,
        offer: &PairingOffer,
    ) -> Result<(), RegistryRefusal> {
        if let Some(device) = self.devices.iter_mut().find(|d| d.id == offer.device_id) {
            device.name = offer.name.clone();
            device.door = offer.door.clone();
            return Ok(());
        }
        if self.devices.len() >= config.max_devices as usize {
            return Err(RegistryRefusal::RegistryFull);
        }
        self.devices.push(Device {
            id: offer.device_id.clone(),
            name: offer.name.clone(),
            door: offer.door.clone(),
            kind: DeviceKind::Remote,
            state: ConnectionState::Paired,
            last_seen_ms: 0,
        });
        Ok(())
    }

    /// Remove a paired computer. Returns true when a
    /// device was removed.
    pub fn remove(&mut self, device_id: &str) -> bool {
        let before = self.devices.len();
        self.devices.retain(|d| d.id != device_id);
        self.devices.len() != before
    }

    /// One device by id.
    pub fn get(&self, device_id: &str) -> Option<&Device> {
        self.devices.iter().find(|d| d.id == device_id)
    }

    /// Move one device's connection state. Only the
    /// line layer's real outcomes call this.
    pub fn set_state(
        &mut self,
        device_id: &str,
        state: ConnectionState,
        now_ms: i64,
    ) -> Result<(), RegistryRefusal> {
        let device = self
            .devices
            .iter_mut()
            .find(|d| d.id == device_id)
            .ok_or(RegistryRefusal::UnknownDevice)?;
        device.state = state;
        if state == ConnectionState::Connected {
            device.last_seen_ms = now_ms;
        }
        Ok(())
    }

    /// How many devices the registry holds, for pulses
    /// (counts only).
    pub fn count(&self) -> usize {
        self.devices.len()
    }

    /// How many devices currently read connected, for
    /// pulses (counts only).
    pub fn connected_count(&self) -> usize {
        self.devices
            .iter()
            .filter(|d| d.state == ConnectionState::Connected)
            .count()
    }
}

/// Which sheet filter is active.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SheetFilter {
    /// Every paired device.
    All,
    /// Only remote devices (every paired computer this
    /// phase; the row exists as the study shape).
    Remote,
}

/// One row of the Devices sheet, as data the shell
/// renders. The shell draws; this module decides.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct SheetRow {
    /// Row kind: filter, device, empty, or connect.
    pub kind: String,
    /// Row label.
    pub label: String,
    /// Device id for device rows, empty otherwise.
    pub device_id: String,
    /// Connection state name for device rows.
    pub state: String,
    /// True on the active filter row.
    pub checked: bool,
}

/// The whole Devices sheet as one JSON-ready model.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sheet {
    /// Sheet title from the named setting.
    pub title: String,
    /// Filter, device, empty, and connect rows, in
    /// render order.
    pub rows: Vec<SheetRow>,
    /// How many devices the sheet is showing.
    pub shown: usize,
    /// How many devices exist in total.
    pub total: usize,
}

/// Build the Devices sheet model for one filter and
/// one search text. The connect row is always last and
/// always exactly one. The empty row appears only when
/// the registry holds nothing at all, so a search that
/// matches nothing reads as no rows, not as the empty
/// state lying about pairing.
pub fn sheet(config: &LinkConfig, registry: &Registry, filter: SheetFilter, search: &str) -> Sheet {
    let mut rows = vec![
        SheetRow {
            kind: "filter".to_owned(),
            label: config.all_label.clone(),
            device_id: String::new(),
            state: String::new(),
            checked: filter == SheetFilter::All,
        },
        SheetRow {
            kind: "filter".to_owned(),
            label: config.remote_label.clone(),
            device_id: String::new(),
            state: String::new(),
            checked: filter == SheetFilter::Remote,
        },
    ];
    let needle = search.trim().to_lowercase();
    let mut shown = 0usize;
    for device in &registry.devices {
        let in_filter = match filter {
            SheetFilter::All => true,
            SheetFilter::Remote => device.kind == DeviceKind::Remote,
        };
        if !in_filter {
            continue;
        }
        if !needle.is_empty() && !device.name.to_lowercase().contains(&needle) {
            continue;
        }
        shown += 1;
        rows.push(SheetRow {
            kind: "device".to_owned(),
            label: format!("{} ({})", device.name, device.state.plain()),
            device_id: device.id.clone(),
            state: device.state.name().to_owned(),
            checked: false,
        });
    }
    if registry.devices.is_empty() {
        rows.push(SheetRow {
            kind: "empty".to_owned(),
            label: config.empty_text.clone(),
            device_id: String::new(),
            state: String::new(),
            checked: false,
        });
    }
    rows.push(SheetRow {
        kind: "connect".to_owned(),
        label: config.connect_label.clone(),
        device_id: String::new(),
        state: String::new(),
        checked: false,
    });
    Sheet {
        title: config.sheet_label.clone(),
        rows,
        shown,
        total: registry.devices.len(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pairing;

    fn config() -> LinkConfig {
        LinkConfig {
            enabled: true,
            sheet_label: "Devices".to_owned(),
            all_label: "All devices".to_owned(),
            remote_label: "Remote".to_owned(),
            empty_text: "No devices connected".to_owned(),
            connect_label: "Connect a Computer...".to_owned(),
            pairing_hint: "hint".to_owned(),
            pairing_payload_max_chars: 2_048,
            device_name_max_chars: 60,
            max_devices: 2,
            reconnect_base_delay_ms: 2_000,
            reconnect_max_delay_ms: 30_000,
            reconnect_max_attempts: 3,
            run_frame_label: "Started on".to_owned(),
        }
    }

    fn offer(id: &str, name: &str) -> PairingOffer {
        let text = format!(
            "{{\"v\":1,\"device_id\":\"{id}\",\"name\":\"{name}\",\"door\":\"ws://door\",\"remote_control\":true,\"token\":\"pair-secret-123\"}}"
        );
        pairing::gate(&config(), &text).expect("gate")
    }

    #[test]
    fn registry_never_stores_the_token() {
        let mut registry = Registry::default();
        registry
            .pair(&config(), &offer("pc-1", "Desk"))
            .expect("pair");
        let json = registry.to_json();
        assert!(!json.contains("pair-secret-123"), "registry leaked token");
        assert!(!json.contains("token"), "registry carries a token field");
    }

    #[test]
    fn empty_sheet_is_honest_with_one_connect_row() {
        let view = sheet(&config(), &Registry::default(), SheetFilter::All, "");
        assert_eq!(view.total, 0);
        assert!(view.rows.iter().any(|r| r.kind == "empty"));
        assert_eq!(view.rows.iter().filter(|r| r.kind == "connect").count(), 1);
        assert_eq!(view.rows.last().map(|r| r.kind.as_str()), Some("connect"));
    }

    #[test]
    fn sheet_reads_real_state_and_filters() {
        let mut registry = Registry::default();
        registry
            .pair(&config(), &offer("pc-1", "Desk"))
            .expect("pair");
        registry
            .set_state("pc-1", ConnectionState::Connected, 500)
            .expect("state");
        let view = sheet(&config(), &registry, SheetFilter::Remote, "");
        let row = view
            .rows
            .iter()
            .find(|r| r.kind == "device")
            .expect("device row");
        assert_eq!(row.state, "connected");
        assert_eq!(row.label, "Desk (Connected)");
        let searched = sheet(&config(), &registry, SheetFilter::All, "nope");
        assert_eq!(searched.shown, 0);
        assert!(!searched.rows.iter().any(|r| r.kind == "empty"));
    }

    #[test]
    fn pair_twice_refreshes_and_cap_refuses() {
        let mut registry = Registry::default();
        registry
            .pair(&config(), &offer("pc-1", "Desk"))
            .expect("pair");
        registry
            .pair(&config(), &offer("pc-1", "Desk 2"))
            .expect("re-pair");
        assert_eq!(registry.count(), 1);
        assert_eq!(registry.get("pc-1").expect("get").name, "Desk 2");
        registry
            .pair(&config(), &offer("pc-2", "Lap"))
            .expect("pair 2");
        assert_eq!(
            registry.pair(&config(), &offer("pc-3", "Third")),
            Err(RegistryRefusal::RegistryFull)
        );
    }

    #[test]
    fn corrupt_store_reads_empty_with_a_note() {
        let (registry, note) = Registry::from_json("{broken");
        assert_eq!(registry.count(), 0);
        assert!(note.is_some());
    }
}
