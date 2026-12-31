package net.itak.phoneagent;

import android.view.View;

/**
 * One primary destination as a content module (0.36.134,
 * David's frame law: "Pulling modules into the sockets").
 *
 * The static frame is AppShell: it is built once, owns the
 * content socket and the one BottomNav instance, and never
 * rebuilds either. A destination module is pulled into the
 * socket when its section is tapped and pulled back out
 * when another section takes the socket; the module's view
 * is created once and kept, so its scroll position and
 * in-progress state survive the swap untouched.
 *
 * The contract is deliberately narrow: the shell asks for
 * the module's section name, its view, and tells it when
 * it becomes visible (onShow) and when it leaves the
 * socket (onHide). Everything else, rows, dialogs, doors,
 * is the module's own business, in its own files, talking
 * to the rest of the app through the host activity it was
 * built with.
 */
public interface DestinationModule {

    /** The BottomNav section name this module answers to
     *  (BottomNavPolicy's spelling: PROS, CREWS, SETTINGS). */
    String section();

    /** The module's root view, built once. The shell adds
     *  it to the content socket and toggles its visibility;
     *  it is never rebuilt on a switch. */
    View view();

    /** The module is now the visible destination. Refresh
     *  what the world may have changed while it was away
     *  (the old per-activity onResume job). */
    void onShow();

    /** The module is leaving the socket. Stop anything
     *  that only runs while visible (the old onPause job). */
    void onHide();
}
