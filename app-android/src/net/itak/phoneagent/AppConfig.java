package net.itak.phoneagent;

/** Named settings for the app. Nothing magic lives buried in code:
 *  if a value matters, it sits here where a settings screen (or a
 *  future dashboard) can read it. */
public final class AppConfig {
    /** Our own collector on our own server. Never a vendor cloud. */
    public static final String PULSE_URL = "https://pulse.itak.live/pulse";
    /** Label that keeps random internet noise out of the collector.
     *  It is a knock, not a lock: pulses carry no chat content and
     *  no secrets, by design. */
    public static final String PULSE_KEY = "phone-agent-pulse-v1";
    public static final long HEARTBEAT_MS = 60_000L;
    public static final int MAX_TOKENS = 1024;
    public static final int DIAG_TAIL_LINES = 10;
    public static final int DIAG_TAIL_CHARS = 1500;
    public static final int QUEUE_CAP = 100;

    private AppConfig() {}
}
