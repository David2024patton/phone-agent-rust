package net.itak.phoneagent;

/**
 * Standalone tests for RoomReturnPolicy, the pure
 * decision half of the room return (0.36.135). No
 * Android runtime is needed: compile this file together
 * with RoomReturnPolicy.java and run it.
 *
 *   javac -d /tmp/rrpt RoomReturnPolicy.java RoomReturnPolicyTest.java
 *   java -cp /tmp/rrpt net.itak.phoneagent.RoomReturnPolicyTest
 *
 * The shapes pinned (David's room memory, 2026-12-31):
 * whether a room's remembered conversation comes back
 * at all is the reopen decision's call (the core's
 * decide_start under the reopen switch); this policy
 * only decides the shape of the return. A conversation
 * screen still alive and still the one the user last
 * stood in is brought forward untouched, because it
 * alone holds the unsent composer text and the scroll
 * exactly as they were left. Any other case opens the
 * conversation fresh from the store.
 */
public final class RoomReturnPolicyTest {

    private static int passed = 0;

    private static void check(String name, boolean cond) {
        if (!cond) {
            throw new AssertionError(name + " failed");
        }
        passed++;
        System.out.println("ok - " + name);
    }

    public static void main(String[] args) {
        // The bring-forward case: the remembered screen
        // is alive and is the conversation last stood in.
        check("alive and front-most brings forward",
            RoomReturnPolicy.decideOpenMode(true, true)
                == RoomReturnPolicy.OpenMode.BRING_FORWARD);

        // Alive but no longer the conversation last stood
        // in: the user has moved on to another
        // conversation since, so the remembered one opens
        // fresh rather than surfacing a buried screen.
        check("alive but not front-most opens fresh",
            RoomReturnPolicy.decideOpenMode(true, false)
                == RoomReturnPolicy.OpenMode.OPEN_FRESH);

        // No live screen (backed out of, or a new
        // process): a fresh open is the only road.
        check("not alive opens fresh",
            RoomReturnPolicy.decideOpenMode(false, false)
                == RoomReturnPolicy.OpenMode.OPEN_FRESH);

        // The front-most fact alone never suffices: a
        // front conversation that is not the remembered
        // thread's screen is a different conversation.
        check("front-most without the instance opens fresh",
            RoomReturnPolicy.decideOpenMode(false, true)
                == RoomReturnPolicy.OpenMode.OPEN_FRESH);

        System.out.println("RoomReturnPolicyTest: " + passed
            + " checks passed");
    }
}
