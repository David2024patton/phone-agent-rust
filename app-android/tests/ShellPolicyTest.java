package net.itak.phoneagent;

/**
 * Standalone tests for ShellPolicy, the pure decision
 * half of the static frame (0.36.134). No Android
 * runtime is needed: compile this file together with
 * BottomNavPolicy.java and ShellPolicy.java and run it.
 *
 *   javac -d /tmp/spt BottomNavPolicy.java ShellPolicy.java ShellPolicyTest.java
 *   java -cp /tmp/spt net.itak.phoneagent.ShellPolicyTest
 *
 * The shapes pinned (David's frame law, 2026-12-31;
 * two different screens, 0.36.136): the five bar
 * sections map onto five destinations, with Assistant
 * and Code as two separate home screens, not two modes
 * of one; a tap inside the shell never names an
 * activity, only a socket swap, a home screen landing,
 * or no move; and Back at a swapped-in destination
 * returns to a home screen inside the frame instead of
 * leaving the app.
 */
public final class ShellPolicyTest {

    private static int passed = 0;

    private static void check(String name, boolean cond) {
        if (!cond) {
            throw new AssertionError(name + " failed");
        }
        passed++;
        System.out.println("ok - " + name);
    }

    public static void main(String[] args) {
        // Section to destination mapping: five sections,
        // five destinations, the two rooms apart.
        check("Assistant is its own destination",
            ShellPolicy.ASSISTANT.equals(
                ShellPolicy.destinationForSection("ASSISTANT")));
        check("Code is its own destination",
            ShellPolicy.CODE.equals(
                ShellPolicy.destinationForSection("CODE")));
        check("the two rooms are different destinations",
            !ShellPolicy.destinationForSection("ASSISTANT")
                .equals(ShellPolicy.destinationForSection("CODE")));
        check("Pros is its own destination",
            ShellPolicy.PROS.equals(
                ShellPolicy.destinationForSection("PROS")));
        check("Crews is its own destination",
            ShellPolicy.CREWS.equals(
                ShellPolicy.destinationForSection("CREWS")));
        check("Settings is its own destination",
            ShellPolicy.SETTINGS.equals(
                ShellPolicy.destinationForSection("SETTINGS")));
        check("unknown section has no destination",
            ShellPolicy.destinationForSection("CHATS") == null);
        check("null section has no destination",
            ShellPolicy.destinationForSection(null) == null);
        check("Assistant is a home section",
            ShellPolicy.isHomeSection("ASSISTANT"));
        check("Code is a home section",
            ShellPolicy.isHomeSection("CODE"));
        check("Pros is not a home section",
            !ShellPolicy.isHomeSection("PROS"));
        check("unknown is not a home section",
            !ShellPolicy.isHomeSection("CHATS"));
        check("Assistant destination is a home destination",
            ShellPolicy.isHomeDestination(ShellPolicy.ASSISTANT));
        check("Code destination is a home destination",
            ShellPolicy.isHomeDestination(ShellPolicy.CODE));
        check("Pros destination is not a home destination",
            !ShellPolicy.isHomeDestination(ShellPolicy.PROS));
        check("null is not a home destination",
            !ShellPolicy.isHomeDestination(null));

        // Taps inside the shell.
        for (String s : BottomNavPolicy.ORDER) {
            check("tap on active " + s + " is no move",
                ShellPolicy.decideTap(s, s)
                    == ShellPolicy.TapAction.NONE);
        }
        check("Pros from Assistant swaps the destination in",
            ShellPolicy.decideTap("PROS", "ASSISTANT")
                == ShellPolicy.TapAction.SHOW_DESTINATION);
        check("Settings from Pros swaps the destination in",
            ShellPolicy.decideTap("SETTINGS", "PROS")
                == ShellPolicy.TapAction.SHOW_DESTINATION);
        check("Crews from Settings swaps the destination in",
            ShellPolicy.decideTap("CREWS", "SETTINGS")
                == ShellPolicy.TapAction.SHOW_DESTINATION);
        check("Assistant from Pros lands on the Assistant screen",
            ShellPolicy.decideTap("ASSISTANT", "PROS")
                == ShellPolicy.TapAction.SHOW_HOME);
        check("Code from Pros lands on the Code screen",
            ShellPolicy.decideTap("CODE", "PROS")
                == ShellPolicy.TapAction.SHOW_HOME);
        check("Code from Settings lands on the Code screen",
            ShellPolicy.decideTap("CODE", "SETTINGS")
                == ShellPolicy.TapAction.SHOW_HOME);
        check("Code from Assistant is a screen swap, not a mode flip",
            ShellPolicy.decideTap("CODE", "ASSISTANT")
                == ShellPolicy.TapAction.SHOW_HOME);
        check("Assistant from Code is a screen swap, not a mode flip",
            ShellPolicy.decideTap("ASSISTANT", "CODE")
                == ShellPolicy.TapAction.SHOW_HOME);
        check("unknown tap is no move",
            ShellPolicy.decideTap("CHATS", "ASSISTANT")
                == ShellPolicy.TapAction.NONE);
        check("null tap is no move",
            ShellPolicy.decideTap(null, "ASSISTANT")
                == ShellPolicy.TapAction.NONE);

        // Back inside the frame.
        check("Back at Pros goes home",
            ShellPolicy.decideBack(ShellPolicy.PROS)
                == ShellPolicy.BackAction.GO_HOME);
        check("Back at Crews goes home",
            ShellPolicy.decideBack(ShellPolicy.CREWS)
                == ShellPolicy.BackAction.GO_HOME);
        check("Back at Settings goes home",
            ShellPolicy.decideBack(ShellPolicy.SETTINGS)
                == ShellPolicy.BackAction.GO_HOME);
        check("Back at the Assistant screen passes through",
            ShellPolicy.decideBack(ShellPolicy.ASSISTANT)
                == ShellPolicy.BackAction.PASS_THROUGH);
        check("Back at the Code screen passes through",
            ShellPolicy.decideBack(ShellPolicy.CODE)
                == ShellPolicy.BackAction.PASS_THROUGH);
        check("Back at an unknown destination passes through",
            ShellPolicy.decideBack("CHATS")
                == ShellPolicy.BackAction.PASS_THROUGH);
        check("Back at null passes through",
            ShellPolicy.decideBack(null)
                == ShellPolicy.BackAction.PASS_THROUGH);

        System.out.println("ShellPolicyTest: "
            + passed + " checks passed");
    }
}
