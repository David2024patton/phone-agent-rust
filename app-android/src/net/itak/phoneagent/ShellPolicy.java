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
 * socket, or nothing.
 *
 * Destinations (0.36.136, David's order: two different
 * screens again): ASSISTANT and CODE are separate home
 * screens, each its own destination, reversing the
 * 0.36.134 shape where one home destination carried the
 * two as modes of a single surface. A conversation
 * belongs to the room it was created in, and moving
 * between the rooms is navigation between these two
 * destinations, never a change inside a chat. PROS,
 * CREWS, and SETTINGS are their own destinations as
 * before. The conversation screen is not a destination;
 * it stays its own activity and its bar taps route here
 * by intent (see DRIFT-0.36.134.md and
 * DRIFT-0.36.136.md).
 */
public final class ShellPolicy {
    private ShellPolicy() {}

    public static final String ASSISTANT = "ASSISTANT";
    public static final String CODE = "CODE";
    public static final String PROS = "PROS";
    public static final String CREWS = "CREWS";
    public static final String SETTINGS = "SETTINGS";

    /** What a tap inside the shell asks for. */
    public enum TapAction {
        /** The tapped section is already showing: no move. */
        NONE,
        /** Show the tapped section's home screen
         *  (Assistant or Code), pulled into the socket
         *  in place. */
        SHOW_HOME,
        /** Swap the tapped section's destination module
         *  into the content socket. */
        SHOW_DESTINATION
    }

    /** The destination a bar section belongs to. Since
     *  0.36.136 every section names its own destination:
     *  Assistant and Code are two different screens, not
     *  two modes of one. An unknown name maps to null,
     *  never a guess. */
    public static String destinationForSection(String section) {
        if (BottomNavPolicy.ASSISTANT.equals(section)) return ASSISTANT;
        if (BottomNavPolicy.CODE.equals(section)) return CODE;
        if (BottomNavPolicy.PROS.equals(section)) return PROS;
        if (BottomNavPolicy.CREWS.equals(section)) return CREWS;
        if (BottomNavPolicy.SETTINGS.equals(section)) return SETTINGS;
        return null;
    }

    /** True when the section is one of the two home
     *  screens (Assistant or Code). */
    public static boolean isHomeSection(String section) {
        return ASSISTANT.equals(section) || CODE.equals(section);
    }

    /** True when the destination is one of the two home
     *  screens (Assistant or Code). */
    public static boolean isHomeDestination(String destination) {
        return ASSISTANT.equals(destination)
            || CODE.equals(destination);
    }

    /** Decide a tap inside the shell, given the section
     *  currently marked on the bar. Same section is no
     *  move; a home section shows that room's own screen
     *  (even from another destination, and even when the
     *  other home screen is the one in the socket); any
     *  other section swaps its destination module in. */
    public static TapAction decideTap(String tapped, String activeSection) {
        if (tapped == null || tapped.equals(activeSection)) {
            return TapAction.NONE;
        }
        String dest = destinationForSection(tapped);
        if (dest == null) return TapAction.NONE;
        if (isHomeDestination(dest)) return TapAction.SHOW_HOME;
        return TapAction.SHOW_DESTINATION;
    }

    /** What Back means at a destination. At Pros, Crews,
     *  or Settings, Back returns to the home screen the
     *  user last stood in, inside the frame instead of
     *  leaving the app; at a home screen (or anywhere
     *  unknown) Back passes through to the host's own
     *  behavior. */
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
