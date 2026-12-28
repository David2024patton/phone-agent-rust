package net.itak.phoneagent;

import org.json.JSONObject;

/**
 * The Java face of the word error rate (WER) ceiling
 * enforcement in the Rust core (pa-voice-in, module wer).
 *
 * A grade measures one transcript against words that are
 * known to be right: a graded clip, a calibration check,
 * the gate a transcription road must pass. Live dictation
 * has no known right words, so this class grades only
 * what a caller hands it with a reference, and says so.
 *
 * The ceiling itself is the named setting the core reads
 * (voice_wer_ceiling_percent, carried here through
 * VoiceConfig), and enforcement has its own named switch
 * (voice_wer_enforcement_enabled). What a breach does is
 * the core's ruling, surfaced here verbatim: the breach
 * is flagged in plain words on the diag channel and in
 * the verdict reason, and the transcript is kept. A grade
 * never drops the user's words.
 */
public final class VoiceWer {

    /** The grade action when the rate is within the
     *  ceiling, or nothing could be measured. */
    public static final String ACTION_KEEP = "keep";
    /** The grade action on a breach with enforcement on:
     *  flagged, and the transcript kept. */
    public static final String ACTION_FLAG_AND_KEEP = "flag_and_keep";
    /** The grade action on a breach with enforcement off
     *  under its named opt-out: reported only. */
    public static final String ACTION_NOT_ENFORCED = "not_enforced";

    /** True when a rate could be measured at all. */
    public final boolean measured;
    /** Word edits between the reference and the transcript. */
    public final int edits;
    /** Words in the reference. */
    public final int referenceWords;
    /** The measured rate in tenths of a percent. */
    public final int werTenthsPercent;
    /** The ceiling the grade ran against, in percent. */
    public final int ceilingPercent;
    /** True when the measured rate is at or under the ceiling. */
    public final boolean withinCeiling;
    /** One of the ACTION words above. */
    public final String action;
    /** The verdict in plain words, safe to show verbatim. */
    public final String reason;
    /** True when a road carrying this rate passes the WER gate. */
    public final boolean roadGateOk;
    /** The road gate verdict in plain words. */
    public final String roadGateReason;

    private VoiceWer(boolean measured, int edits, int referenceWords,
                     int werTenthsPercent, int ceilingPercent,
                     boolean withinCeiling, String action, String reason,
                     boolean roadGateOk, String roadGateReason) {
        this.measured = measured;
        this.edits = edits;
        this.referenceWords = referenceWords;
        this.werTenthsPercent = werTenthsPercent;
        this.ceilingPercent = ceilingPercent;
        this.withinCeiling = withinCeiling;
        this.action = action;
        this.reason = reason;
        this.roadGateOk = roadGateOk;
        this.roadGateReason = roadGateReason;
    }

    /** True when this grade breached the ceiling with
     *  enforcement on: flagged, words kept. */
    public boolean isBreach() {
        return ACTION_FLAG_AND_KEEP.equals(action);
    }

    /**
     * Grade one transcript against its known reference
     * through the core. A failed call comes back as an
     * unmeasured verdict whose reason says the grade
     * could not run, never as a fake zero rate.
     */
    public static VoiceWer grade(String referenceText,
                                 String transcriptText) {
        try {
            String json = Core.nativeVoiceWerGradeJson(
                referenceText == null ? "" : referenceText,
                transcriptText == null ? "" : transcriptText);
            if (json != null && !json.trim().isEmpty()) {
                JSONObject o = new JSONObject(json.trim());
                if (o.optBoolean("ok", false)) {
                    return new VoiceWer(
                        o.optBoolean("measured", false),
                        o.optInt("edits", 0),
                        o.optInt("referenceWords", 0),
                        o.optInt("werTenthsPercent", 0),
                        o.optInt("ceilingPercent", 0),
                        o.optBoolean("withinCeiling", true),
                        o.optString("action", ACTION_KEEP),
                        o.optString("reason", ""),
                        o.optBoolean("roadGateOk", false),
                        o.optString("roadGateReason", ""));
                }
            }
            Core.nativeDiag("voice: WER grade returned no verdict");
        } catch (Exception e) {
            Core.nativeDiag("voice: WER grade failed: " + e);
        }
        return new VoiceWer(false, 0, 0, 0,
            VoiceConfig.get().werCeilingPercent, true, ACTION_KEEP,
            "The word error rate grade could not run, so no rate"
                + " was measured. The transcript is kept ungraded.",
            false,
            "This transcription road has no word error rate"
                + " measurement yet, so it cannot pass the WER gate.");
    }
}
