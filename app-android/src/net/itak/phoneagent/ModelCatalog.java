package net.itak.phoneagent;

/** The models the first-run chooser offers. Sizes are exact bytes,
 *  verified against the hosts on 2026-12-15. */
public final class ModelCatalog {
    public static final class Entry {
        public final String id, title, blurb, url, fileName;
        public final long bytes;
        Entry(String id, String title, String blurb, String url, String fileName, long bytes) {
            this.id = id; this.title = title; this.blurb = blurb;
            this.url = url; this.fileName = fileName; this.bytes = bytes;
        }
        public String sizeText() {
            return String.format(java.util.Locale.US, "%.2f GB", bytes / 1_000_000_000.0);
        }
    }

    public static final Entry LIGHT = new Entry(
        "light", "Lightweight",
        "For quick responses and simple tasks.",
        "https://huggingface.co/unsloth/Qwen3.5-0.8B-GGUF/resolve/main/Qwen3.5-0.8B-Q4_K_M.gguf",
        "model-0.8b-q4_k_m.gguf", 532517120L);

    public static final Entry BALANCED = new Entry(
        "balanced", "Balanced",
        "For a balance of speed and accuracy.",
        "https://huggingface.co/unsloth/Qwen3.5-2B-GGUF/resolve/main/Qwen3.5-2B-Q4_K_M.gguf",
        "model-2b-q4_k_m.gguf", 1280835840L);

    public static final Entry POWERFUL = new Entry(
        "powerful", "Powerful",
        "Heavier model for the best accuracy. Recommended.",
        ModelRef.URL, ModelRef.FILE_NAME, ModelRef.EXPECTED_BYTES);

    public static final Entry[] ALL = {LIGHT, BALANCED, POWERFUL};

    public static Entry byFileName(String fileName) {
        for (Entry e : ALL) if (e.fileName.equals(fileName)) return e;
        return null;
    }

    private ModelCatalog() {}
}
