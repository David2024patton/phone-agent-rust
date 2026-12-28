package net.itak.phoneagent;

import java.util.List;
import java.util.Locale;

/**
 * Pure switcher math for answer versions (KG3, 0.36.65):
 * given one turn's version ids, oldest first, and the id
 * of the version the thread currently holds, this seam
 * answers where the switcher stands, which version a
 * previous or next step lands on, and what the switcher
 * label says. No Android types, so the plain JVM test
 * (AnswerVersionSwitchTest) can pin the whole behavior.
 *
 * The order is the store's order: oldest first, and the
 * current version is the newest until the user switches
 * to an older one, so the position is wherever the
 * current id sits in the list, never an assumption.
 */
public final class AnswerVersionSwitch {

    private AnswerVersionSwitch() {}

    /** How many versions the switcher can show. */
    public static int count(List<String> versionIds) {
        return versionIds == null ? 0 : versionIds.size();
    }

    /**
     * The 0-based position of the current version in the
     * oldest-first list, or -1 when the current id is not
     * in the list (no versions, or a stale id).
     */
    public static int position(List<String> versionIds, String currentId) {
        if (versionIds == null || currentId == null) return -1;
        for (int i = 0; i < versionIds.size(); i++) {
            if (currentId.equals(versionIds.get(i))) return i;
        }
        return -1;
    }

    /** True when a previous (older) version exists. */
    public static boolean hasPrevious(List<String> versionIds, String currentId) {
        return position(versionIds, currentId) > 0;
    }

    /** True when a next (newer) version exists. */
    public static boolean hasNext(List<String> versionIds, String currentId) {
        int pos = position(versionIds, currentId);
        return pos >= 0 && pos < count(versionIds) - 1;
    }

    /**
     * The id a step of `delta` (negative for older,
     * positive for newer) lands on, clamped at both ends:
     * a step past an end stays on the end version. Null
     * when the current id is not in the list.
     */
    public static String step(List<String> versionIds, String currentId, int delta) {
        int pos = position(versionIds, currentId);
        if (pos < 0) return null;
        int target = pos + delta;
        if (target < 0) target = 0;
        if (target > versionIds.size() - 1) target = versionIds.size() - 1;
        return versionIds.get(target);
    }

    /**
     * The switcher label for a 0-based position and a
     * count, through the named count format setting
     * (Java String.format shape, two %d slots: the
     * 1-based position, then the count). A broken format
     * falls back to the plain "position / count" shape
     * instead of throwing into the meta row.
     */
    public static String label(String countFormat, int position, int count) {
        int shown = position + 1;
        if (countFormat != null && !countFormat.isEmpty()) {
            try {
                return String.format(Locale.US, countFormat, shown, count);
            } catch (Exception ignored) {
                // Fall through to the plain shape below.
            }
        }
        return shown + " / " + count;
    }
}
