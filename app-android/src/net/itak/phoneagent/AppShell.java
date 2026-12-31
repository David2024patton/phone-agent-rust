package net.itak.phoneagent;

import android.app.Activity;
import android.view.View;
import android.widget.FrameLayout;
import android.widget.LinearLayout;

import java.util.HashMap;
import java.util.Map;

/**
 * The static frame (0.36.134, David's order): one shell,
 * built once, that owns the content socket and the one
 * BottomNav instance. Before this release every primary
 * screen was its own activity building its own bar, so a
 * tap tore the whole window down and rebuilt it, bar
 * included; 0.36.131 had made the bars identical in size
 * and place, but identical is not the same bar, and David
 * felt the rebuild on his phone. Here the frame never
 * rebuilds: a tap swaps which destination module sits in
 * the socket, and the bar only moves its active mark.
 *
 * The home surface is the frame's first destination,
 * supplied by the host (HomeActivity) as a ready view.
 * Pros, Crews, and Settings are DestinationModules the
 * factory builds on first use; each module's view is
 * created once, added to the socket once, and afterwards
 * only its visibility changes, so scroll positions and
 * in-progress state survive switches exactly as they
 * were left. Modules are told onShow when they take the
 * socket and onHide when they leave it, which carries
 * the refresh and pause jobs their old activities did in
 * onResume and onPause.
 *
 * The tap decisions are ShellPolicy's (pure, pinned by
 * ShellPolicyTest); this class is the Android half that
 * carries them out. Telemetry is Beacon names and counts
 * only: one pulse per destination swap, no content.
 *
 * A landing on a home section by section navigation is
 * a room entry (0.36.135): the host is told which room
 * was entered, and the room restores the conversation
 * it remembers (ReopenLast's room road). Back at a
 * destination also lands home inside the frame, but it
 * is not a room entry: the user asked for the room's
 * home surface itself, so no restore fires and no loop
 * can form (Back from a restored conversation lands on
 * the home surface the frame is already showing, which
 * enters nothing).
 */
public final class AppShell {

    /** Builds a destination module on first use. The host
     *  owns the mapping from destination name to module,
     *  so the shell never names a concrete screen. */
    public interface ModuleFactory {
        DestinationModule create(String destination);
    }

    /** The host's home-mode landing: the shell asks, the
     *  host applies its own mode switch in place. */
    public interface HomeModeHost {
        void applyHomeMode(boolean codeMode);
    }

    /** A room entry (0.36.135): the shell landed the
     *  user in a home room by section navigation, and
     *  the host restores the conversation that room
     *  remembers, if any. Back-driven landings never
     *  fire this. */
    public interface RoomEntryHost {
        void onRoomEntered(boolean codeMode);
    }

    private final Activity act;
    private final LinearLayout shell;
    private final FrameLayout socket;
    private final BottomNav nav;
    private final View homeView;
    private final HomeModeHost modeHost;
    private final RoomEntryHost roomEntryHost;
    private final ModuleFactory factory;
    private final Map<String, DestinationModule> modules =
        new HashMap<>();
    private String currentDestination = ShellPolicy.HOME;
    private String currentSection;
    // The home section the bar last stood on (Assistant or
    // Code), so Back from a destination returns to the home
    // mode the user actually left, not a default.
    private String lastHomeSection;

    public AppShell(Activity act, View homeView, String initialSection,
                    String initialHomeSection,
                    HomeModeHost modeHost, RoomEntryHost roomEntryHost,
                    ModuleFactory factory) {
        this.act = act;
        this.homeView = homeView;
        this.modeHost = modeHost;
        this.roomEntryHost = roomEntryHost;
        this.factory = factory;
        this.currentSection = initialSection;
        this.lastHomeSection = ShellPolicy.isHomeSection(initialHomeSection)
            ? initialHomeSection : BottomNavPolicy.ASSISTANT;

        socket = new FrameLayout(act);
        socket.setBackgroundColor(UiTheme.COLOR_BG);
        socket.addView(homeView, new FrameLayout.LayoutParams(
            FrameLayout.LayoutParams.MATCH_PARENT,
            FrameLayout.LayoutParams.MATCH_PARENT));

        shell = new LinearLayout(act);
        shell.setOrientation(LinearLayout.VERTICAL);
        shell.setBackgroundColor(UiTheme.COLOR_BG);
        shell.addView(socket, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));
        nav = BottomNav.attach(act, BottomNav.Section.valueOf(
            BottomNavPolicy.isSection(initialSection)
                ? initialSection : BottomNavPolicy.ASSISTANT));
        nav.setSectionTapHandler(section -> {
            onSectionTap(section);
            return true;
        });
        shell.addView(nav.view());
    }

    /** The frame's root view: socket above, bar below. */
    public View view() { return shell; }

    /** The one bar instance, for hosts that move its mark
     *  themselves (HomeActivity's mode segment). */
    public BottomNav nav() { return nav; }

    /** The destination currently in the socket
     *  (ShellPolicy's names). */
    public String currentDestination() { return currentDestination; }

    /** The bar section currently marked. */
    public String currentSection() { return currentSection; }

    private void onSectionTap(BottomNav.Section section) {
        ShellPolicy.TapAction action =
            ShellPolicy.decideTap(section.name(), currentSection);
        switch (action) {
            case NONE:
                return;
            case SHOW_HOME:
                showHome(section == BottomNav.Section.CODE);
                return;
            case SHOW_DESTINATION:
                showSection(section.name());
                return;
        }
    }

    /** Land on the home destination in the named mode. The
     *  host applies the mode in place; the socket swap and
     *  the bar's mark happen here. A landing by section
     *  navigation is a room entry, so the room's
     *  remembered conversation is restored over the home
     *  surface; the Back-driven landing below is not an
     *  entry and restores nothing. */
    public void showHome(boolean codeMode) {
        showHome(codeMode, true);
    }

    private void showHome(boolean codeMode, boolean roomEntry) {
        String section = codeMode
            ? BottomNavPolicy.CODE : BottomNavPolicy.ASSISTANT;
        swapTo(ShellPolicy.HOME);
        lastHomeSection = section;
        currentSection = section;
        nav.setActive(BottomNav.Section.valueOf(section));
        modeHost.applyHomeMode(codeMode);
        if (roomEntry && roomEntryHost != null) {
            roomEntryHost.onRoomEntered(codeMode);
        }
    }

    /** Swap a section into the socket. A home section lands
     *  on the home destination in its mode; Pros, Crews,
     *  and Settings pull their module into the socket,
     *  building it on first use. An unknown section is no
     *  move, never a guess. */
    public void showSection(String section) {
        if (section == null) return;
        String dest = ShellPolicy.destinationForSection(section);
        if (dest == null) {
            Core.nativeDiag("shell: unknown section " + section);
            return;
        }
        if (ShellPolicy.HOME.equals(dest)) {
            showHome(BottomNavPolicy.CODE.equals(section));
            return;
        }
        if (section.equals(currentSection)) return;
        swapTo(dest);
        currentSection = section;
        nav.setActive(BottomNav.Section.valueOf(section));
    }

    /** The one swap: the outgoing destination is hidden
     *  (and told), the incoming one is shown (and told).
     *  Nothing is rebuilt and nothing leaves the socket;
     *  visibility is the whole move. */
    private void swapTo(String dest) {
        if (dest.equals(currentDestination)) {
            // Already in the socket: a return to a visible
            // destination still refreshes it, the way
            // onResume did when its activity came forward.
            DestinationModule m = modules.get(dest);
            if (m != null) m.onShow();
            return;
        }
        DestinationModule outgoing = modules.get(currentDestination);
        if (outgoing != null) outgoing.onHide();
        homeView.setVisibility(ShellPolicy.HOME.equals(dest)
            ? View.VISIBLE : View.GONE);
        for (Map.Entry<String, DestinationModule> e : modules.entrySet()) {
            e.getValue().view().setVisibility(
                e.getKey().equals(dest) ? View.VISIBLE : View.GONE);
        }
        DestinationModule incoming = modules.get(dest);
        if (incoming == null && !ShellPolicy.HOME.equals(dest)) {
            incoming = factory.create(dest);
            modules.put(dest, incoming);
            incoming.view().setVisibility(View.VISIBLE);
            socket.addView(incoming.view(),
                new FrameLayout.LayoutParams(
                    FrameLayout.LayoutParams.MATCH_PARENT,
                    FrameLayout.LayoutParams.MATCH_PARENT));
        }
        currentDestination = dest;
        if (incoming != null) incoming.onShow();
        Core.nativePulse("shell_destination");
        Core.nativeDiag("shell: destination " + dest);
    }

    /** Back inside the frame: at a swapped-in destination,
     *  Back returns to the home destination in the mode
     *  the user left. True when the frame took the press. */
    public boolean handleBack() {
        if (ShellPolicy.decideBack(currentDestination)
                != ShellPolicy.BackAction.GO_HOME) {
            return false;
        }
        // Back lands on the room's home surface itself:
        // not a room entry, so no conversation is restored
        // over the surface the user just asked for.
        showHome(BottomNavPolicy.CODE.equals(lastHomeSection), false);
        return true;
    }

    /** The host came forward again (its onResume): the
     *  visible destination refreshes, the way its own
     *  activity's onResume used to run. Home refreshes
     *  itself in the host and is not a module. */
    public void onHostResume() {
        DestinationModule m = modules.get(currentDestination);
        if (m != null) m.onShow();
    }

    /** The host is leaving (its onPause): the visible
     *  destination is told, so pollers and the like stop
     *  with it, as its old onPause did. */
    public void onHostPause() {
        DestinationModule m = modules.get(currentDestination);
        if (m != null) m.onHide();
    }
}
