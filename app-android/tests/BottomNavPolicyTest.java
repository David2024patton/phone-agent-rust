package net.itak.phoneagent;

/**
 * Standalone tests for BottomNavPolicy, the pure
 * decision half of the bottom navigation bar (0.36.130).
 * No Android runtime is needed: compile this file
 * together with BottomNavPolicy.java and run it.
 *
 *   javac -d /tmp/bnpt BottomNavPolicy.java BottomNavPolicyTest.java
 *   java -cp /tmp/bnpt net.itak.phoneagent.BottomNavPolicyTest
 *
 * The shapes pinned (David's order, 2026-12-30): the
 * bar order is Assistant, Code, Pros, Crews, Settings,
 * with no Chats stop anywhere; Crews sits immediately
 * left of Settings, right after Pros; a tap on the
 * active section is no move; Assistant and Code land on
 * the home surface; Pros, Crews, and Settings open
 * their own activities; and the home surface's section
 * follows its mode, so a cold start never marks a
 * section the surface is not in.
 */
public final class BottomNavPolicyTest {

    private static int passed = 0;

    private static void check(String name, boolean cond) {
        if (!cond) {
            throw new AssertionError(name + " failed");
        }
        passed++;
        System.out.println("ok - " + name);
    }

    public static void main(String[] args) {
        // The bar order, exactly as ordered.
        check("five sections on the bar",
            BottomNavPolicy.ORDER.length == 5);
        check("Assistant first",
            BottomNavPolicy.ORDER[0].equals("ASSISTANT"));
        check("Code second",
            BottomNavPolicy.ORDER[1].equals("CODE"));
        check("Pros third",
            BottomNavPolicy.ORDER[2].equals("PROS"));
        check("Crews fourth, right after Pros",
            BottomNavPolicy.ORDER[3].equals("CREWS"));
        check("Settings last, right after Crews",
            BottomNavPolicy.ORDER[4].equals("SETTINGS"));
        boolean chatsPresent = false;
        for (String s : BottomNavPolicy.ORDER) {
            if (s.equals("CHATS")) chatsPresent = true;
        }
        check("no Chats stop on the bar", !chatsPresent);
        check("Chats is not a section",
            !BottomNavPolicy.isSection("CHATS"));
        check("Crews is a section",
            BottomNavPolicy.isSection("CREWS"));
        check("null is not a section",
            !BottomNavPolicy.isSection(null));

        // A tap on the active section is no move, for
        // every section.
        for (String s : BottomNavPolicy.ORDER) {
            check("tap on active " + s + " is no move",
                BottomNavPolicy.decide(s, s)
                    == BottomNavPolicy.Decision.NONE);
        }

        // Assistant and Code land on the home surface.
        check("Assistant from Pros goes home",
            BottomNavPolicy.decide("ASSISTANT", "PROS")
                == BottomNavPolicy.Decision.GO_HOME);
        check("Code from Assistant goes home",
            BottomNavPolicy.decide("CODE", "ASSISTANT")
                == BottomNavPolicy.Decision.GO_HOME);
        check("Assistant from Crews goes home",
            BottomNavPolicy.decide("ASSISTANT", "CREWS")
                == BottomNavPolicy.Decision.GO_HOME);
        check("Code from Settings goes home",
            BottomNavPolicy.decide("CODE", "SETTINGS")
                == BottomNavPolicy.Decision.GO_HOME);

        // Pros, Crews, and Settings open their activities.
        check("Pros opens its activity",
            BottomNavPolicy.decide("PROS", "ASSISTANT")
                == BottomNavPolicy.Decision.OPEN_ACTIVITY);
        check("Crews opens its activity",
            BottomNavPolicy.decide("CREWS", "PROS")
                == BottomNavPolicy.Decision.OPEN_ACTIVITY);
        check("Crews opens from Settings too",
            BottomNavPolicy.decide("CREWS", "SETTINGS")
                == BottomNavPolicy.Decision.OPEN_ACTIVITY);
        check("Settings opens its activity",
            BottomNavPolicy.decide("SETTINGS", "CREWS")
                == BottomNavPolicy.Decision.OPEN_ACTIVITY);

        // Unknown names never guess a move.
        check("unknown section is no move",
            BottomNavPolicy.decide("CHATS", "ASSISTANT")
                == BottomNavPolicy.Decision.NONE);
        check("null tap is no move",
            BottomNavPolicy.decide(null, "ASSISTANT")
                == BottomNavPolicy.Decision.NONE);

        // The home surface's section follows its mode.
        check("Code mode marks Code",
            BottomNavPolicy.homeSectionForMode(true)
                .equals("CODE"));
        check("Assistant mode marks Assistant",
            BottomNavPolicy.homeSectionForMode(false)
                .equals("ASSISTANT"));

        System.out.println("BottomNavPolicyTest: "
            + passed + " checks passed");
    }
}
