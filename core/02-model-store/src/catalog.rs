//! The model catalog: the entries the first-run chooser offers,
//! and the size label formatting shared by them.

/// One model the first-run chooser offers. Sizes are exact bytes,
/// verified against the hosts on 2026-12-15 (per the Java catalog).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry {
    /// Stable short id: "light", "balanced", or "powerful".
    pub id: &'static str,
    /// Display title shown on the chooser card.
    pub title: &'static str,
    /// One-line description shown on the chooser card.
    pub blurb: &'static str,
    /// Plain typing-speed line shown on the chooser card, in
    /// the phone's terms: how fast this tier answers on the
    /// phone's own processor, relative to the other tiers.
    pub speed_line: &'static str,
    /// Download URL of the GGUF file.
    pub url: &'static str,
    /// File name the model is stored under on the phone.
    pub file_name: &'static str,
    /// Exact size of the download, in bytes. A file on disk counts
    /// as complete only when its length equals this.
    pub bytes: u64,
}

impl Entry {
    /// Size label as the Java `Entry.sizeText()` formats it.
    pub fn size_text(&self) -> String {
        size_text(self.bytes)
    }

    /// Name of the partial-download file for this entry: the file
    /// name plus ".part", as the Java code builds it.
    pub fn part_file_name(&self) -> String {
        format!("{}.part", self.file_name)
    }
}

/// The catalog, in chooser order (smallest first), matching
/// `ModelCatalog.ALL` in the Java code.
pub fn catalog() -> [Entry; 3] {
    [
        Entry {
            id: "light",
            title: "Lightweight",
            blurb: "For quick responses and simple tasks.",
            speed_line: "Fastest typing on this phone",
            url: "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/main/Qwen3.5-0.8B-Q4_K_M.gguf",
            file_name: "model-0.8b-q4_k_m.gguf",
            bytes: 532_517_120,
        },
        Entry {
            id: "balanced",
            title: "Balanced",
            blurb: "For a balance of speed and accuracy.",
            speed_line: "Slower, thinks a bit more",
            url: "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf",
            file_name: "model-2b-q4_k_m.gguf",
            bytes: 1_280_835_840,
        },
        Entry {
            id: "powerful",
            title: "Powerful",
            blurb: "Heavier model for the best accuracy.",
            speed_line: "Slowest, best answers",
            url: "https://huggingface.co/tpnlabs/Qwen3.5-4B-SOMPOA-heresy-v2-TPN-GGUF/resolve/main/Qwen3.5-4B-SOMPOA-heresy-v2-Q4_K_M.gguf",
            file_name: "model-q4_k_m.gguf",
            bytes: 2_708_804_288,
        },
    ]
}

/// Format a byte count the way the Java `sizeText()` does:
/// decimal gigabytes with two places, for example "2.71 GB".
pub fn size_text(bytes: u64) -> String {
    format!("{:.2} GB", bytes as f64 / 1_000_000_000.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_matches_java_exactly() {
        let c = catalog();
        assert_eq!(c.len(), 3);

        assert_eq!(c[0].id, "light");
        assert_eq!(c[0].title, "Lightweight");
        assert_eq!(c[0].blurb, "For quick responses and simple tasks.");
        assert_eq!(c[0].speed_line, "Fastest typing on this phone");
        assert_eq!(
            c[0].url,
            "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/main/Qwen3.5-0.8B-Q4_K_M.gguf"
        );
        assert_eq!(c[0].file_name, "model-0.8b-q4_k_m.gguf");
        assert_eq!(c[0].bytes, 532_517_120);

        assert_eq!(c[1].id, "balanced");
        assert_eq!(c[1].title, "Balanced");
        assert_eq!(c[1].blurb, "For a balance of speed and accuracy.");
        assert_eq!(c[1].speed_line, "Slower, thinks a bit more");
        assert_eq!(
            c[1].url,
            "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf"
        );
        assert_eq!(c[1].file_name, "model-2b-q4_k_m.gguf");
        assert_eq!(c[1].bytes, 1_280_835_840);

        assert_eq!(c[2].id, "powerful");
        assert_eq!(c[2].title, "Powerful");
        assert_eq!(c[2].blurb, "Heavier model for the best accuracy.");
        assert_eq!(c[2].speed_line, "Slowest, best answers");
        assert_eq!(
            c[2].url,
            "https://huggingface.co/tpnlabs/Qwen3.5-4B-SOMPOA-heresy-v2-TPN-GGUF/resolve/main/Qwen3.5-4B-SOMPOA-heresy-v2-Q4_K_M.gguf"
        );
        assert_eq!(c[2].file_name, "model-q4_k_m.gguf");
        assert_eq!(c[2].bytes, 2_708_804_288);
    }

    #[test]
    fn size_text_matches_java_format() {
        assert_eq!(size_text(532_517_120), "0.53 GB");
        assert_eq!(size_text(1_280_835_840), "1.28 GB");
        assert_eq!(size_text(2_708_804_288), "2.71 GB");
        let c = catalog();
        assert_eq!(c[0].size_text(), "0.53 GB");
        assert_eq!(c[2].size_text(), "2.71 GB");
    }

    #[test]
    fn part_file_name_appends_part() {
        let c = catalog();
        assert_eq!(c[2].part_file_name(), "model-q4_k_m.gguf.part");
    }
}
