//! Notification wording and progress math for the
//! update download service. One source, so the service
//! notification and the card never format the same
//! progress two ways. Sizes use mebibytes, the updater
//! card's own unit.

/// Bytes in one mebibyte, the updater's display unit.
pub const BYTES_PER_MB: f64 = 1_048_576.0;

/// Whole percent of `total` that `done` covers, clamped
/// to 0..=100. An unknown total reads 0.
pub fn percent(done: i64, total: i64) -> i64 {
    if total <= 0 || done <= 0 {
        return 0;
    }
    (done.saturating_mul(100) / total).clamp(0, 100)
}

fn mb(bytes: i64) -> String {
    format!("{:.1}", bytes.max(0) as f64 / BYTES_PER_MB)
}

/// The foreground notification's text for one snapshot.
/// The wording mirrors the updater card's downloading
/// body, so the notification and the card agree.
pub fn notification_text(
    phase: crate::state::Phase,
    version_name: &str,
    done: i64,
    total: i64,
) -> String {
    use crate::state::Phase;
    match phase {
        Phase::Downloading => {
            if total > 0 {
                format!(
                    "Downloading update {}: {}% downloaded: {} / {} MB",
                    version_name,
                    percent(done, total),
                    mb(done),
                    mb(total)
                )
            } else {
                format!(
                    "Downloading update {}: {} MB so far",
                    version_name,
                    mb(done)
                )
            }
        }
        Phase::Verifying => format!(
            "Checking update {}: the downloaded file is being checked",
            version_name
        ),
        Phase::Ready => format!("Update {} is downloaded and checked", version_name),
        Phase::Failed | Phase::Refused => {
            format!("Update {} did not finish", version_name)
        }
        _ => format!("Update {}", version_name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Phase;

    #[test]
    fn percent_clamps_and_handles_unknown_total() {
        assert_eq!(percent(0, 100), 0);
        assert_eq!(percent(50, 100), 50);
        assert_eq!(percent(150, 100), 100);
        assert_eq!(percent(10, 0), 0);
        assert_eq!(percent(-5, 100), 0);
    }

    #[test]
    fn downloading_text_names_version_percent_and_sizes() {
        let t = notification_text(Phase::Downloading, "0.36.112", 524_288, 1_048_576);
        assert_eq!(
            t,
            "Downloading update 0.36.112: 50% downloaded: 0.5 / 1.0 MB"
        );
    }

    #[test]
    fn verifying_and_ready_texts_are_plain() {
        assert!(notification_text(Phase::Verifying, "0.36.112", 1, 1).contains("being checked"));
        assert!(
            notification_text(Phase::Ready, "0.36.112", 1, 1).contains("downloaded and checked")
        );
    }
}
