package net.itak.phoneagent;

/**
 * The per-reply model stamp: the one place that turns the
 * identity of the model that actually produced a reply into
 * the line stored on that reply's message record and rendered
 * under it.
 *
 * Before 0.36.61 the stamp was never recorded at all. The live
 * meta row read the screen's current selection at render time
 * and a restored thread read the thread's own recorded model,
 * so a thread created under the on-device model kept stamping
 * every reply "Lightweight" (the local entry's tier title)
 * even after the conversation moved to an API model, and two
 * replies in one thread could carry different stamps while
 * only one model had answered. The stamp now binds at the
 * seam where the reply is produced: ChatEngine captures it
 * from the provider that served the turn (the router's served
 * line when the router switched doors, the loaded entry
 * otherwise), ChatRunner stores it on the message as it is
 * appended, and every render, live or restored, reads the
 * message's own stamp. A message with no stamp (every message
 * stored before this release, and harness-written failure
 * notes, which no model produced) renders no model line at
 * all rather than borrowing the thread's or the screen's
 * current model.
 */
public final class ServedStamp {

    /** Separator between the model name and its door in a
     *  stamp line, the same separator the model pill uses. */
    public static final String SEPARATOR = " \u00B7 ";

    /** Final segment of a local stamp line (ModelEntry's pill
     *  label shape ends with it), so a reader can tell a stamp
     *  the on-device model produced from a remote one. */
    public static final String LOCAL_SUFFIX = "Local";

    private ServedStamp() {}

    /**
     * The stamp for a turn the loaded entry served itself:
     * the entry's own stamp line (ModelEntry.stampLine). An
     * absent entry stamps nothing.
     */
    public static String ofEntry(ModelEntry entry) {
        return entry == null ? "" : entry.stampLine();
    }

    /**
     * The stamp for a turn the router handed to a different
     * remote door than the one the turn started with: the
     * model id that door actually served, with the door's
     * display name. The entry the turn started with is never
     * consulted here; the switch is invisible in the thread
     * except through this truthful stamp (and the router's
     * own switch log).
     */
    public static String ofRoutedRemote(String modelId,
                                        String providerName) {
        String name = modelId == null ? "" : modelId.trim();
        if (providerName == null || providerName.isEmpty()) {
            return name;
        }
        if (name.isEmpty()) return providerName;
        return name + SEPARATOR + providerName;
    }

    /** True when a stamp line names the on-device model. */
    public static boolean isLocalLine(String line) {
        return line != null
            && line.endsWith(SEPARATOR + LOCAL_SUFFIX);
    }
}
