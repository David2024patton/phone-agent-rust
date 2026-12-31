package net.itak.phoneagent;

/**
 * The pure decision half of the static frame (0.36.134):
 * which destination a bottom bar section belongs to, what
 * a tap inside the shell means, and what Back means at
 * each destination. No Android types, so the standalone
 * JVM suite ShellPolicyTest can pin every rule.
 *
 * The frame law this serves (David, 2026-12-31): the main
 * app is static like frames; the bottom bar is called
 * from one module; content modules are pulled into the
 * socket. A tap inside the shell therefore never names an
 * activity: it names a destination to swap into the
 * socket, or a home mode to land on, or nothing.
 *
 * Destinations: HOME (the home surface, carrying both
 * the Assistant and Code sections as its two modes),
 * PROS, CREWS, SETTINGS. The conversation screen is not a
 * destination in this release; it stays its own activity
 * and its bar taps route here by intent (see
 * DRIFT-0.36.134.md).
 */
public final class ShellPolicy {
    private ShellPolicy() {}

    public static final String HOME = "HOME";
    public static final String PROS = "PROS";
    public static final String CREWS = "CREWS";
    public static final String SETTINGS = "SETTINGS";

    /** What a tap inside the shell asks for. */
    public enum TapAction {
        /** The tapped section is already showing: no move. */
        NONE,
        /** Show the home destination in the tapped
         *  section's home mode (Assistant or Code). */
        SHOW_HOME,
        /** Swap the tapped section's destination module
         *  into the content socket. */
        SHOW_DESTINATION
    }

    /** The destination a bar section belongs to. Assistant
     *  and Code are the home destination's two modes, so
     *  both map to HOME. An unknown name maps to null,
     *  never a guess. */
    public static String destinationForSection(String section) {
        if (BottomNavPolicy.ASSISTANT.equals(section)
                || BottomNavPolicy.CODE.equals(section)) {
            return HOME;
        }
        if (BottomNavPolicy.PROS.equals(section)) return PROS;
        if (BottomNavPolicy.CREWS.equals(section)) return CREWS;
        if (BottomNavPolicy.SETTINGS.equals(section)) return SETTINGS;
        return null;
    }

    /** True when the section is one of the home modes. */
    public static boolean isHomeSection(String section) {
        return HOME.equals(destinationForSection(section));
    }

    /** Decide a tap inside the shell, given the section
     *  currently marked on the bar. Same section is no
     *  move; a home mode lands on the home destination in
     *  that mode (even from another destination, and even
     *  when the home destination is already in the socket
     *  in the other mode); any other section swaps its
     *  destination module in. */
    public static TapAction decideTap(String tapped, String activeSection) {
        if (tapped == null || tapped.equals(activeSection)) {
            return TapAction.NONE;
        }
        String dest = destinationForSection(tapped);
        if (dest == null) return TapAction.NONE;
        if (HOME.equals(dest)) return TapAction.SHOW_HOME;
        return TapAction.SHOW_DESTINATION;
    }

    /** What Back means at a destination. At Pros, Crews,
     *  or Settings, Back returns to the home destination
     *  inside the frame instead of leaving the app; at
     *  home (or anywhere unknown) Back passes through to
     *  the host's own behavior. */
    public enum BackAction { GO_HOME, PASS_THROUGH }

    public static BackAction decideBack(String currentDestination) {
        if (PROS.equals(currentDestination)
                || CREWS.equals(currentDestination)
                || SETTINGS.equals(currentDestination)) {
            return BackAction.GO_HOME;
        }
        return BackAction.PASS_THROUGH;
    }
}
