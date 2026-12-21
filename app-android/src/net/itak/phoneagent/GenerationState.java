package net.itak.phoneagent;

import java.util.concurrent.CopyOnWriteArrayList;

/**
 * The app's current generation state, held in one place so any
 * surface can read it or listen for it: IDLE when no reply is
 * being produced, WORKING while a chat turn is thinking or
 * answering. ChatRunner sets WORKING when a turn starts and
 * IDLE when the turn settles, on every exit path (the turn
 * listener's done callback is the single settle point, and the
 * engine reports refusals through it too).
 *
 * The first listener is the workspace hero emblem
 * (HeroEmblemView), which registers while it is visible and
 * unregisters when it leaves the window, so a detached surface
 * never hears about state it cannot show. Listeners are called
 * on whatever thread set the state, which may be a background
 * generation thread; a listener that touches views must post
 * to its own thread, the way HeroEmblemView does.
 */
public final class GenerationState {

    public enum State { IDLE, WORKING }

    public interface Listener {
        void onGenerationState(State state);
    }

    private static volatile State current = State.IDLE;
    private static final CopyOnWriteArrayList<Listener> LISTENERS =
        new CopyOnWriteArrayList<>();

    private GenerationState() {}

    public static State current() {
        return current;
    }

    /** Sets the state and notifies listeners, only on a real change. */
    public static void set(State next) {
        if (next == null || next == current) return;
        current = next;
        for (Listener l : LISTENERS) {
            try {
                l.onGenerationState(next);
            } catch (Throwable ignored) {
                // One listener's failure never blocks the others
                // or the generation path that set the state.
            }
        }
    }

    public static void addListener(Listener l) {
        if (l != null && !LISTENERS.contains(l)) LISTENERS.add(l);
    }

    public static void removeListener(Listener l) {
        if (l != null) LISTENERS.remove(l);
    }
}
