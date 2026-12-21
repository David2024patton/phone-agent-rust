package net.itak.phoneagent;

import android.content.Context;

import java.io.File;

/**
 * The playbooks seam opener (Phase 10), the MemoryKey
 * pattern: at app start the core is told where the user's
 * own playbooks live and where the approval pins file
 * lives, and it opens the skills catalog there. The user
 * root sits in the external files dir when the phone has
 * one, so the owner can drop playbook folders into it with
 * a file manager; on a phone with no external files dir it
 * falls back to a folder inside the app files dir. The
 * pins file always sits in the app files dir, where only
 * this app can reach it.
 */
public final class SkillsKey {
    private SkillsKey() {}

    /** The folder name the user's playbooks live under,
     *  in whichever files dir the phone gives us. */
    public static final String USER_DIR_NAME = "skills";

    /** The folder name used inside the app files dir when
     *  the phone has no external files dir. */
    public static final String USER_DIR_FALLBACK_NAME = "skills-user";

    /** The approval pins file name, in the app files dir. */
    public static final String PINS_FILE_NAME = "skills-pins.json";

    /**
     * The folder the user's own playbooks live in: the
     * "skills" folder under the external files dir when the
     * phone has one, else the "skills-user" folder inside
     * the app files dir. The Playbooks screen shows this
     * path when the catalog cannot name its own root.
     */
    public static File userRoot(Context ctx) {
        File external = ctx.getExternalFilesDir(null);
        if (external != null) {
            return new File(external, USER_DIR_NAME);
        }
        return new File(ctx.getFilesDir(), USER_DIR_FALLBACK_NAME);
    }

    /** The approval pins file, in the app files dir. */
    public static File pinsFile(Context ctx) {
        return new File(ctx.getFilesDir(), PINS_FILE_NAME);
    }

    /**
     * Open the skills catalog in the core, pointing it at
     * the user root and the pins file. True when the core
     * opened it. A failure is logged in plain words and
     * returns false; opening playbooks must never block the
     * app starting, so callers treat false as "playbooks
     * are not available this run" and carry on.
     */
    public static boolean open(Context ctx) {
        try {
            boolean opened = Core.nativeSkillsOpen(
                userRoot(ctx).getAbsolutePath(),
                pinsFile(ctx).getAbsolutePath());
            if (!opened) {
                Core.nativeDiag("skills: catalog not opened, "
                    + "the core refused the user root or the "
                    + "pins path");
            }
            return opened;
        } catch (Throwable t) {
            try {
                Core.nativeDiag("skills: catalog open failed: "
                    + t.getClass().getSimpleName());
            } catch (Throwable ignored) {}
            return false;
        }
    }
}
