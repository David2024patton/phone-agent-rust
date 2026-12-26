package net.itak.phoneagent;

/**
 * Alpha83's own privilege interface (0.36.59): the binder
 * contract between the app and Alpha83's own privileged
 * server. The transaction codes and the descriptor are
 * pinned in the core too (core/29-privilege-bridge
 * client.rs) so the two sides cannot drift silently.
 *
 * Every name here is Alpha83's own: the descriptor, the
 * permission, and the provider authority all live under
 * the app's own package, net.itak.phoneagent.
 */
public final class IAlpha83Privilege {
    private IAlpha83Privilege() {}

    /** Binder interface descriptor. */
    public static final String DESCRIPTOR =
        "net.itak.phoneagent.IAlpha83Privilege";

    /** Alpha83's own permission guarding the provider. */
    public static final String PERMISSION =
        "net.itak.phoneagent.permission.ALPHA83_PRIVILEGE";

    /** Provider authority that hands the app the binder. */
    public static final String AUTHORITY =
        "net.itak.phoneagent.alpha83_privilege";

    /** The app package the server serves. */
    public static final String PACKAGE = "net.itak.phoneagent";

    /** Transaction: ping. Reply: int 1. */
    public static final int TX_PING = 1;
    /** Transaction: getUid. Reply: the server uid (int). */
    public static final int TX_GET_UID = 2;
    /** Transaction: checkPermission. Request: package
     *  name (string). Reply: int 1 granted, 0 not. */
    public static final int TX_CHECK_PERMISSION = 3;
    /** Transaction: exec. Request: command words (string
     *  array). Reply: exit code (int), output (string). */
    public static final int TX_EXEC = 4;
    /** Transaction: input. Request: input tool words.
     *  Reply: exit code (int). */
    public static final int TX_INPUT = 5;
}
