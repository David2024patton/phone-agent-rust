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
 * rebuilds: a tap swaps which destination sits in the
 * socket, and the bar only moves its active mark.
 *
 * Five destinations (0.36.136, David's order: two
 * different screens again). Assistant and Code are two
 * separate home screens, reversing the 0.36.134 shape
 * where one home destination carried them as two modes
 * of one surface that was rebuilt on every switch. The
 * host supplies one home container holding both room
 * screens and shows the named room inside it (RoomHost);
 * each room's screen is built once and afterwards only
 * its visibility changes, so neither screen is rebuilt
 * when the user moves between the rooms, and a tap on
 * Code from Pros swaps the Code screen into the socket
 * in place, never a new window. Pros, Crews, and
 * Settings are DestinationModules the factory builds on
 * first use; each module's view is created once, added
 * to the socket once, and afterwards only its visibility
 * changes, so scroll positions and in-progress state
 * survive switches exactly as they were left. Modules
 * are told onShow when they take the socket and onHide
 * when they leave it, which carries the refresh and
 * pause jobs their old activities did in onResume and
 * onPause.
 *
 * The tap decisions are ShellPolicy's (pure, pinned by
 * ShellPolicyTest); this class is the Android half that
 * carries them out. Telemetry is Beacon names and counts
 * only: one pulse per destination swap, no content.
 *
 * A landing on a home screen by section navigation is
 * a room entry (0.36.135): the host is told which room
 * was entered, and the room restores the conversation
 * it remembers (ReopenLast's room road). Back at a
 * destination also lands on a home screen inside the
 * frame, but it is not a room entry: the user asked for
 * the room's home surface itself, so no restore fires
 * and no loop can form (Back from a restored
 * conversation lands on the home surface the frame is
 * already showing, which enters nothing).
 */
public final class AppShell {

    /** Builds a destination module on first use. The host
     *  owns the mapping from destination name to module,
     *  so the shell never names a concrete screen. */
    public interface ModuleFactory {
        DestinationModule create(String destination);
    }

    /** The host's home screens: the shell names the room,
     *  the host shows that room's own screen inside the
     *  home container it supplied. */
    public interface RoomHost {
        void showRoom(boolean codeMode);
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
    private final RoomHost roomHost;
    private final RoomEntryHost roomEntryHost;
    private final ModuleFactory factory;
    private final Map<String, DestinationModule> modules =
        new HashMap<>();
    private String currentDestination;
    private String currentSection;
    // The home section the bar last stood on (Assistant or
    // Code), so Back from a destination returns to the home
    // screen the user actually left, not a default.
    private String lastHomeSection;

    public AppShell(Activity act, View homeView, String initialSection,
                    String initialHomeSection,
                    RoomHost roomHost, RoomEntryHost roomEntryHost,
                    ModuleFactory factory) {
        this.act = act;
        this.homeView = homeView;
        this.roomHost = roomHost;
        this.roomEntryHost = roomEntryHost;
        this.factory = factory;
        this.lastHomeSection = ShellPolicy.isHomeSection(initialHomeSection)
            ? initialHomeSection : BottomNavPolicy.ASSISTANT;
        // The socket starts on the home screen, so the
        // bookkeeping starts there too, whatever section
        // the arrival named; the landing on the named
        // section happens by the showSection call at the
        // end of this constructor. (Naming the arrival in
        // currentSection here instead short-circuited
        // that landing on its same-section guard: the bar
        // marked a module the socket never showed.)
        this.currentSection = this.lastHomeSection;
        this.currentDestination =
            ShellPolicy.destinationForSection(this.lastHomeSection);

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
        // The first landing: an arrival naming a section
        // shows it from the first frame, a module arrival
        // included; a home arrival shows that room's
        // screen and counts as a room entry, the way a
        // section navigation landing does.
        showSection(initialSection);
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
                showHomeScreen(section == BottomNav.Section.CODE, true);
                return;
            case SHOW_DESTINATION:
                showSection(section.name());
                return;
        }
    }

    /** Land on the named room's home screen. The host
     *  shows that room's own screen inside its container;
     *  the socket swap and the bar's mark happen here. A
     *  landing by section navigation is a room entry, so
     *  the room's remembered conversation is restored
     *  over the home surface; the Back-driven landing
     *  below is not an entry and restores nothing. */
    public void showHomeScreen(boolean codeMode, boolean roomEntry) {
        String section = codeMode
            ? BottomNavPolicy.CODE : BottomNavPolicy.ASSISTANT;
        String dest = ShellPolicy.destinationForSection(section);
        leaveModuleIfAny();
        homeView.setVisibility(View.VISIBLE);
        currentDestination = dest;
        lastHomeSection = section;
        currentSection = section;
        nav.setActive(BottomNav.Section.valueOf(section));
        Core.nativeDiag("shell: home " + section);
        roomHost.showRoom(codeMode);
        if (roomEntry && roomEntryHost != null) {
            roomEntryHost.onRoomEntered(codeMode);
        }
    }

    /** Swap a section into the socket. A home section
     *  lands on that room's home screen; Pros, Crews, and
     *  Settings pull their module into the socket,
     *  building it on first use. An unknown section is no
     *  move, never a guess. */
    public void showSection(String section) {
        if (section == null) return;
        String dest = ShellPolicy.destinationForSection(section);
        if (dest == null) {
            Core.nativeDiag("shell: unknown section " + section);
            return;
        }
        if (ShellPolicy.isHomeDestination(dest)) {
            showHomeScreen(BottomNavPolicy.CODE.equals(section), true);
            return;
        }
        if (section.equals(currentSection)) return;
        swapToModule(dest);
        currentSection = section;
        nav.setActive(BottomNav.Section.valueOf(section));
    }

    /** Hide the module currently in the socket, if any,
     *  telling it the way its old activity was told on
     *  pause. Home screens are not modules; leaving one
     *  hides nothing here, the host's container stays in
     *  the socket and the incoming side covers it. */
    private void leaveModuleIfAny() {
        DestinationModule outgoing = modules.get(currentDestination);
        if (outgoing != null) {
            outgoing.onHide();
            outgoing.view().setVisibility(View.GONE);
        }
    }

    /** The module swap: the outgoing side is hidden (and
     *  told), the incoming module is shown (and told).
     *  Nothing is rebuilt and nothing leaves the socket;
     *  visibility is the whole move. */
    private void swapToModule(String dest) {
        if (dest.equals(currentDestination)) {
            // Already in the socket: a return to a visible
            // destination still refreshes it, the way
            // onResume did when its activity came forward.
            DestinationModule m = modules.get(dest);
            if (m != null) m.onShow();
            return;
        }
        leaveModuleIfAny();
        homeView.setVisibility(View.GONE);
        DestinationModule incoming = modules.get(dest);
        if (incoming == null) {
            incoming = factory.create(dest);
            modules.put(dest, incoming);
            socket.addView(incoming.view(),
                new FrameLayout.LayoutParams(
                    FrameLayout.LayoutParams.MATCH_PARENT,
                    FrameLayout.LayoutParams.MATCH_PARENT));
        }
        incoming.view().setVisibility(View.VISIBLE);
        currentDestination = dest;
        incoming.onShow();
        Core.nativePulse("shell_destination");
        Core.nativeDiag("shell: destination " + dest);
    }

    /** Back inside the frame: at a swapped-in destination,
     *  Back returns to the home screen the user left, in
     *  place. True when the frame took the press. */
    public boolean handleBack() {
        if (ShellPolicy.decideBack(currentDestination)
                != ShellPolicy.BackAction.GO_HOME) {
            return false;
        }
        // Back lands on the room's home surface itself:
        // not a room entry, so no conversation is restored
        // over the surface the user just asked for.
        showHomeScreen(BottomNavPolicy.CODE.equals(lastHomeSection),
            false);
        return true;
    }

    /** The host came forward again (its onResume): the
     *  visible destination refreshes, the way its own
     *  activity's onResume used to run. Home screens
     *  refresh themselves in the host and are not
     *  modules. */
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
