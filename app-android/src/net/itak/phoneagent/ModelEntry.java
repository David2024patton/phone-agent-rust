package net.itak.phoneagent;

/**
 * One model the first-run chooser offers, exactly as the Rust core
 * describes it in the chooser JSON. The fit verdict and the
 * recommended flag are computed in Rust; Java only renders them.
 */
public final class ModelEntry {
    public final String id;
    public final String title;
    public final String blurb;
    /** Plain typing-speed line for the card, from the Rust catalog. */
    public final String speedLine;
    public final String url;
    public final String fileName;
    public final long bytes;
    public final String sizeText;
    /** Rust fit verdict: "comfort", "tight", or "toobig". */
    public final String fit;
    public final boolean recommended;

    ModelEntry(String id, String title, String blurb, String speedLine,
               String url, String fileName, long bytes, String sizeText,
               String fit, boolean recommended) {
        this.id = id;
        this.title = title;
        this.blurb = blurb;
        this.speedLine = speedLine;
        this.url = url;
        this.fileName = fileName;
        this.bytes = bytes;
        this.sizeText = sizeText;
        this.fit = fit;
        this.recommended = recommended;
    }
}
