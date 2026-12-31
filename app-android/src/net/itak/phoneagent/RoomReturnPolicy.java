package net.itak.phoneagent;

/**
 * The pure decision half of the room return (0.36.135):
 * how a room's remembered conversation is brought back
 * once the reopen decision (the core's decide_start, the
 * 0.36.114 mechanism) has ruled that it should be. No
 * Android types, so the standalone JVM suite
 * RoomReturnPolicyTest can pin every rule.
 *
 * Whether a conversation comes back at all is not this
 * policy's call: the named switch, the per-room record,
 * and the thread's existence are the reopen decision's
 * three facts, exactly as at cold start. What remains is
 * the shape of the return, and the tree's preservation
 * rule decides it: a conversation screen is never
 * finished by navigation, so a live instance still holds
 * its unsent composer text and its scroll, and a fresh
 * instance loaded from the store holds neither. Bringing
 * the live instance forward is therefore the only return
 * that keeps the conversation exactly as it was left,
 * but it is only honest when that instance is the
 * conversation the user last stood in. When the user has
 * since stood in another conversation, the remembered
 * one is opened fresh from the store instead: the
 * conversation itself returns, and the buried instance's
 * unsent text is the named cost (see DRIFT-0.36.135).
 */
public final class RoomReturnPolicy {
    private RoomReturnPolicy() {}

    /** How the remembered conversation is opened. */
    public enum OpenMode {
        /** Bring the still-live conversation screen
         *  forward untouched: same instance, same
         *  composer text, same scroll. */
        BRING_FORWARD,
        /** Open the conversation fresh from the store,
         *  the cold start reopen's shape. */
        OPEN_FRESH
    }

    /**
     * Decide the return shape from the two live-instance
     * facts the shell can supply: whether a conversation
     * screen for the remembered thread is still alive in
     * the task, and whether that screen is the
     * conversation the user last stood in (the front-most
     * conversation). Both must hold for a bring-forward;
     * either failing opens fresh.
     */
    public static OpenMode decideOpenMode(boolean instanceAlive,
                                          boolean instanceIsFront) {
        if (instanceAlive && instanceIsFront) {
            return OpenMode.BRING_FORWARD;
        }
        return OpenMode.OPEN_FRESH;
    }
}
