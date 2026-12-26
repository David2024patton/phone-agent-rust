package net.itak.phoneagent;

/**
 * The measured privilege level of Alpha83's own server
 * (0.36.59). A level is only ever what a measured uid
 * implies: root 0, system 1000, shell 2000, an app uid
 * at 10000 or above. This mirrors PrivilegeLevel in
 * core/29-privilege-bridge level.rs, word for word.
 * Nothing here assumes a level: no answer is NONE, and
 * an app uid is APP, never dressed up as privilege.
 */
public enum PrivilegeLevel {
    NONE("Alpha83 privilege server is not running."),
    APP("Alpha83 privilege server is running at app level"
        + " only. It has no extra privilege."),
    ADB_SHELL("Alpha83 privilege server is running at ADB"
        + " level. That level is limited and can change"
        + " with Android versions."),
    SYSTEM("Alpha83 privilege server is running at system"
        + " level."),
    ROOT("Alpha83 privilege server is running at root"
        + " level."),
    UNKNOWN("Alpha83 privilege server answered with a uid"
        + " that matches no known level.");

    public final String userLine;

    PrivilegeLevel(String userLine) {
        this.userLine = userLine;
    }

    /** Maps a measured server uid to its level. */
    public static PrivilegeLevel fromUid(int uid) {
        if (uid == 0) return ROOT;
        if (uid == 1000) return SYSTEM;
        if (uid == 2000) return ADB_SHELL;
        if (uid >= 10000) return APP;
        return UNKNOWN;
    }

    /** True at shell, system, or root level only. */
    public boolean isPrivileged() {
        return this == ADB_SHELL || this == SYSTEM
            || this == ROOT;
    }
}
