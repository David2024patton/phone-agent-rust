//! The package install progress sink: the study's
//! tool-context callback, in this crate's shape.
//!
//! The environment core's install routine reports a
//! status value (phase, current package, completed
//! list, byte counts) through a callback; the run
//! card is a shell surface, so the shell wires the
//! callback when it builds this family's config: it
//! hands the value to the same progress cell the
//! doors read, and the run card shows it while the
//! install runs. The sink is a behavior, not data:
//! it never serializes, and two sinks compare equal
//! only when they are the same sink.

use std::sync::Arc;

use pa_linux_env::InstallStatus;

/// One progress callback, clonable and shareable.
#[derive(Clone)]
pub struct PkgProgressSink {
    sink: Arc<dyn Fn(&InstallStatus) + Send + Sync>,
}

impl PkgProgressSink {
    /// Wrap one callback.
    pub fn new(sink: impl Fn(&InstallStatus) + Send + Sync + 'static) -> Self {
        PkgProgressSink {
            sink: Arc::new(sink),
        }
    }

    /// Hand one status value to the callback.
    pub fn emit(&self, status: &InstallStatus) {
        (self.sink)(status);
    }
}

impl Default for PkgProgressSink {
    fn default() -> Self {
        PkgProgressSink::new(|_| {})
    }
}

impl std::fmt::Debug for PkgProgressSink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PkgProgressSink")
    }
}

impl PartialEq for PkgProgressSink {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.sink, &other.sink)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pa_linux_env::InstallPhase;
    use std::sync::Mutex;

    #[test]
    fn the_sink_carries_status_values() {
        let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let seen_in = seen.clone();
        let sink = PkgProgressSink::new(move |status: &InstallStatus| {
            seen_in.lock().unwrap().push(format!("{:?}", status.phase));
        });
        let mut status = InstallStatus::new(vec!["jq".to_owned()]);
        status.phase = InstallPhase::Downloading;
        sink.emit(&status);
        assert_eq!(seen.lock().unwrap().as_slice(), ["Downloading"]);
        // The default sink swallows quietly.
        PkgProgressSink::default().emit(&status);
    }
}
