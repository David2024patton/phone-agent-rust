package net.itak.phoneagent;

/**
 * The pure decision half of the bottom navigation bar
 * (0.36.130): the section order, what a tap on a section
 * means, and which section the home surface belongs to
 * for a home mode. No Android types, so the standalone
 * JVM suite BottomNavPolicyTest can pin every rule.
 *
 * The bar's sections, in bar order (David's order,
 * 2026-12-30): Assistant, Code, Pros, Crews, Settings.
 * The Chats section is gone: the home surface itself is
 * where conversations live, in its Assistant and Code
 * modes, so a separate Chats stop on the bar only ever
 * moved the highlight and nothing else.
 */
public final class BottomNavPolicy {
    private BottomNavPolicy() {}

    /** Section names in bar order, spelled as the
     *  BottomNav Section enum's constant names (the same
     *  spelling the nav intent extras carry). BottomNav's
     *  Section enum mirrors this list one for one; the
     *  test pins the two together by name. */
    public static final String[] ORDER = {
        "ASSISTANT", "CODE", "PROS", "CREWS", "SETTINGS"
    };

    public static final String ASSISTANT = "ASSISTANT";
    public static final String CODE = "CODE";
    public static final String PROS = "PROS";
    public static final String CREWS = "CREWS";
    public static final String SETTINGS = "SETTINGS";

    /** What a tap asks for. */
    public enum Decision {
        /** The tapped section is already active: no move. */
        NONE,
        /** Land on the home surface in the tapped
         *  section's home mode. */
        GO_HOME,
        /** Open the tapped section's destination. Since
         *  0.36.134 the destination lives in the static
         *  frame's socket, so the Android half routes the
         *  tap to the frame (AppShell in HomeActivity);
         *  the name is kept from when it opened an
         *  activity of its own. */
        OPEN_ACTIVITY
    }

    /** Decide a tap. A tap on the active section is no
     *  move at all; Assistant and Code are home modes and
     *  land on the home surface; Pros, Crews, and
     *  Settings each name a destination (in the frame's
     *  socket since 0.36.134). An unknown section name is
     *  no move, never a guess. */
    public static Decision decide(String tapped, String active) {
        if (tapped == null || tapped.equals(active)) {
            return Decision.NONE;
        }
        if (ASSISTANT.equals(tapped) || CODE.equals(tapped)) {
            return Decision.GO_HOME;
        }
        if (PROS.equals(tapped) || CREWS.equals(tapped)
                || SETTINGS.equals(tapped)) {
            return Decision.OPEN_ACTIVITY;
        }
        return Decision.NONE;
    }

    /** The home surface's section for a home mode: the
     *  Code mode belongs to Code, every other mode to
     *  Assistant. A host that arrives with no named
     *  section marks this one, so the bar and the
     *  surface never disagree. */
    public static String homeSectionForMode(boolean codeMode) {
        return codeMode ? CODE : ASSISTANT;
    }

    /** True when the name is one of the bar's sections. */
    public static boolean isSection(String name) {
        if (name == null) return false;
        for (String s : ORDER) {
            if (s.equals(name)) return true;
        }
        return false;
    }
}
