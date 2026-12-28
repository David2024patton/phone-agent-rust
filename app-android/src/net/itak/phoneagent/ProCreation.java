package net.itak.phoneagent;

import org.json.JSONObject;

/**
 * The Pro creation skill's shell face (Phase 22 addenda
 * two and three): one native call runs a proposal through
 * core/29-pro-creation, which researches first (the basis
 * rides the outcome), forces a filled Examples section,
 * validates the draft through the Pal store's own gate,
 * and settles it under the pro_creation_mode setting: ask
 * holds a prefilled editor draft, auto creates at once,
 * and David's own word creates in either mode.
 *
 * The outcome JSON is {"outcome": "held" | "created" |
 * "refused", "reason": ..., "note": ..., "proposal": {...}}.
 * A held proposal carries the draft Pal under
 * proposal.pal, the basis under proposal.basis, and the
 * researched marking under proposal.researched.
 */
public final class ProCreation {

    private ProCreation() {}

    /** The plain refusal the creation road answers when a
     *  proposal carries no Examples. Mirrors the core's
     *  EMPTY_EXAMPLES_REFUSAL in core/29-pro-creation. */
    public static final String EMPTY_EXAMPLES_REFUSAL =
        "Examples are required. A Pro made by the creation "
        + "skill must show worked examples of good work in "
        + "its specialty, and this proposal has none. "
        + "Nothing was written.";

    private static native String nativeProposePro(
        String creatorJson, String draftJson, String findings,
        String wantedCrew, boolean davidWord);

    /** One proposal outcome, parsed. */
    public static final class Outcome {
        public String outcome = "refused";
        public String reason = "";
        public String note = "";
        public String basis = "";
        public boolean researched = false;
        public Pals.Pal draft = null;
    }

    /**
     * Run one proposal. The creator is the proposing Pro
     * (its capabilities decide the researched marking);
     * the draft is the proposed Pro; findings is what the
     * specialty research produced, empty when there was
     * none. Never throws: a native failure reads as a
     * plain refusal.
     */
    public static Outcome propose(Pals.Pal creator,
                                  Pals.Pal draft,
                                  String findings,
                                  String wantedCrew,
                                  boolean davidWord) {
        Outcome out = new Outcome();
        try {
            String raw = nativeProposePro(
                Pals.palToJson(creator), Pals.palToJson(draft),
                findings == null ? "" : findings,
                wantedCrew == null ? "" : wantedCrew,
                davidWord);
            JSONObject o = new JSONObject(raw);
            out.outcome = o.optString("outcome", "refused");
            out.reason = o.optString("reason", "");
            out.note = o.optString("note", "");
            JSONObject proposal = o.optJSONObject("proposal");
            if (proposal != null) {
                out.basis = proposal.optString("basis", "");
                out.researched =
                    proposal.optBoolean("researched", false);
                JSONObject pal = proposal.optJSONObject("pal");
                if (pal != null) {
                    out.draft = Pals.palFromJson(pal.toString());
                }
            }
            if ("created".equals(out.outcome)) {
                JSONObject pal = o.optJSONObject("pal");
                if (pal != null) {
                    out.draft = Pals.palFromJson(pal.toString());
                }
            }
        } catch (Exception e) {
            Core.nativeDiag("pro creation: the native call failed: " + e);
            out.outcome = "refused";
            out.reason = "The creation call could not run, so "
                + "nothing was written.";
        }
        return out;
    }
}
