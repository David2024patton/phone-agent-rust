//! The model catalog: the entries the first-run chooser offers,
//! and the size label formatting shared by them.

/// The companion file of a multimodal model: the mmproj GGUF
/// that gives the main model its senses. A multimodal model is
/// only whole when both files are on the phone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Companion {
    /// Download URL of the companion GGUF file.
    pub url: &'static str,
    /// File name the companion is stored under on the phone.
    pub file_name: &'static str,
    /// Exact size of the download, in bytes.
    pub bytes: u64,
}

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
    /// The companion mmproj file, for a multimodal model. `None`
    /// for a plain text model, which is complete on its own.
    pub companion: Option<Companion>,
    /// Plain-words line naming the senses beyond text this
    /// model has, for example "Sees photos, hears audio".
    /// Empty for a text-only model.
    pub senses: &'static str,
}

impl Entry {
    /// Size label as the Java `Entry.sizeText()` formats it.
    pub fn size_text(&self) -> String {
        size_text(self.bytes)
    }

    /// Total bytes this entry takes once it is whole on the
    /// phone: the main file plus the companion file when the
    /// entry has one. Fit checks for the library judge an
    /// entry by this total, never by the main file alone.
    pub fn total_bytes(&self) -> u64 {
        self.bytes + self.companion.map(|c| c.bytes).unwrap_or(0)
    }

    /// Whether this model hears audio, read from its senses
    /// line: the line is the one place the senses are named,
    /// so the flag is never a second copy of that fact.
    pub fn supports_audio(&self) -> bool {
        self.senses.to_lowercase().contains("audio")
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
            companion: None,
            senses: "",
        },
        Entry {
            id: "balanced",
            title: "Balanced",
            blurb: "For a balance of speed and accuracy.",
            speed_line: "Slower, thinks a bit more",
            url: "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf",
            file_name: "model-2b-q4_k_m.gguf",
            bytes: 1_280_835_840,
            companion: None,
            senses: "",
        },
        Entry {
            id: "powerful",
            title: "Powerful",
            blurb: "Heavier model for the best accuracy.",
            speed_line: "Slowest, best answers",
            url: "https://huggingface.co/tpnlabs/Qwen3.5-4B-SOMPOA-heresy-v2-TPN-GGUF/resolve/main/Qwen3.5-4B-SOMPOA-heresy-v2-Q4_K_M.gguf",
            file_name: "model-q4_k_m.gguf",
            bytes: 2_708_804_288,
            companion: None,
            senses: "",
        },
    ]
}

/// Extra entries the model library offers beyond the chooser
/// tiers. These never appear in the first-run chooser, which
/// keeps exactly the three tiers from [`catalog`]; the library
/// lists them beside the tiers. Sizes are exact bytes, from
/// the ggml-org repo on Hugging Face.
pub fn library_extras() -> [Entry; 1] {
    [Entry {
        id: "lfm3-omni",
        title: "LFM3-Omni",
        blurb: "For chat that can also see photos and hear audio.",
        speed_line: "Slower, thinks a bit more",
        url: "https://huggingface.co/ggml-org/LFM3-Omni-2B-GGUF/resolve/main/LFM3-Omni-2B-Q4_K_M.gguf",
        file_name: "LFM3-Omni-2B-Q4_K_M.gguf",
        bytes: 1_099_630_048,
        companion: Some(Companion {
            url: "https://huggingface.co/ggml-org/LFM3-Omni-2B-GGUF/resolve/main/mmproj-LFM3-Omni-2B-Q8_0.gguf",
            file_name: "mmproj-LFM3-Omni-2B-Q8_0.gguf",
            bytes: 506_842_432,
        }),
        senses: "Sees photos, hears audio",
    }]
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

        // The tiers are text-only: no companion, no senses,
        // and the total is the main file alone.
        for e in &c {
            assert_eq!(e.companion, None);
            assert_eq!(e.senses, "");
            assert_eq!(e.total_bytes(), e.bytes);
            assert!(!e.supports_audio());
        }
    }

    #[test]
    fn library_extras_carry_the_omni_pair() {
        let extras = library_extras();
        assert_eq!(extras.len(), 1);
        let e = extras[0];
        assert_eq!(e.id, "lfm3-omni");
        assert_eq!(e.title, "LFM3-Omni");
        assert_eq!(e.blurb, "For chat that can also see photos and hear audio.");
        assert_eq!(e.speed_line, "Slower, thinks a bit more");
        assert_eq!(
            e.url,
            "https://huggingface.co/ggml-org/LFM3-Omni-2B-GGUF/resolve/main/LFM3-Omni-2B-Q4_K_M.gguf"
        );
        assert_eq!(e.file_name, "LFM3-Omni-2B-Q4_K_M.gguf");
        assert_eq!(e.bytes, 1_099_630_048);
        let companion = e.companion.expect("the omni entry carries its companion");
        assert_eq!(
            companion.url,
            "https://huggingface.co/ggml-org/LFM3-Omni-2B-GGUF/resolve/main/mmproj-LFM3-Omni-2B-Q8_0.gguf"
        );
        assert_eq!(companion.file_name, "mmproj-LFM3-Omni-2B-Q8_0.gguf");
        assert_eq!(companion.bytes, 506_842_432);
        assert_eq!(e.senses, "Sees photos, hears audio");
        assert!(e.supports_audio());
        // The total the library fit check judges by: main
        // plus companion.
        assert_eq!(e.total_bytes(), 1_099_630_048 + 506_842_432);
        // The extras never leak into the chooser catalog.
        assert!(catalog().iter().all(|t| t.id != e.id));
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
