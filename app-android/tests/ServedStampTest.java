package net.itak.phoneagent;

/**
 * Seam tests for the per-reply model stamp (0.36.61), run on
 * a plain JVM with no Android runtime:
 *
 *   javac -encoding UTF-8 -d /tmp/stamp-test \
 *     app-android/src/net/itak/phoneagent/ModelEntry.java \
 *     app-android/src/net/itak/phoneagent/ServedStamp.java \
 *     app-android/tests/ServedStampTest.java
 *   java -cp /tmp/stamp-test net.itak.phoneagent.ServedStampTest
 *
 * They pin the three bindings the defect report named: an
 * API reply stamps the API model that answered, a local reply
 * stamps the local model that answered (by its real model
 * name, never its tier nickname), and a router-switched reply
 * stamps the model that produced it, not the model the turn
 * started with.
 */
public final class ServedStampTest {

    private static int failures = 0;

    private static void expect(String label, String actual,
                               String expected) {
        if (expected.equals(actual)) {
            System.out.println("PASS " + label + ": " + actual);
        } else {
            failures++;
            System.out.println("FAIL " + label + ": expected <"
                + expected + "> but got <" + actual + ">");
        }
    }

    private static void expectTrue(String label, boolean value) {
        if (value) {
            System.out.println("PASS " + label);
        } else {
            failures++;
            System.out.println("FAIL " + label);
        }
    }

    /** A remote entry the way ModelCatalog builds one for a
     *  provider record: title is the model id, providerId set. */
    private static ModelEntry remoteEntry(String title,
                                          String providerName,
                                          String providerId,
                                          String modelId) {
        return new ModelEntry("remote-" + modelId, title, "", "",
            "", "", 0, "", "", false, providerName, 0, false,
            false, false, "", providerId, modelId);
    }

    /** The bundled on-device entry: its title is the tier
     *  nickname and its model identity lives in the download
     *  address's file name, exactly as the core catalog rows
     *  describe it. */
    private static ModelEntry localEntry() {
        return new ModelEntry("model-lightweight", "Lightweight",
            "", "", "https://example.invalid/models/"
                + "Qwen3.5-0.8B-Q4_K_M.gguf",
            "model-0.8b-q4_k_m.gguf", 0, "", "comfort", true);
    }

    public static void main(String[] args) {
        // An API reply stamps the answering API model and its
        // door, the same name the model pill shows.
        ModelEntry api = remoteEntry("AlphaSi", "API",
            "provider-1", "AlphaSi");
        expect("api reply stamp", ServedStamp.ofEntry(api),
            "AlphaSi \u00B7 API");
        expectTrue("api stamp is not a local stamp",
            !ServedStamp.isLocalLine(ServedStamp.ofEntry(api)));
        expectTrue("api stamp never says Lightweight",
            !ServedStamp.ofEntry(api).contains("Lightweight"));

        // A local reply stamps the local model by its real
        // name and quant, marked as run locally; the tier
        // nickname alone is never the stamp.
        ModelEntry local = localEntry();
        expect("local reply stamp", ServedStamp.ofEntry(local),
            "Qwen3.5-0.8B Q4_K_M \u00B7 Local");
        expectTrue("local stamp reads as local",
            ServedStamp.isLocalLine(ServedStamp.ofEntry(local)));
        expectTrue("local stamp is not the tier nickname",
            !"Lightweight".equals(ServedStamp.ofEntry(local)));

        // A router-switched reply stamps the model that
        // produced it: a different door's model id and name,
        // not the entry the turn started with.
        String started = ServedStamp.ofEntry(api);
        String switched = ServedStamp.ofRoutedRemote(
            "other/model-2", "Other Door");
        expect("router-switched stamp", switched,
            "other/model-2 \u00B7 Other Door");
        expectTrue("switched stamp differs from the start model",
            !switched.equals(started));

        // A router switch down to the on-device model stamps
        // the local model, through the same entry binding.
        expect("router local fallback stamp",
            ServedStamp.ofEntry(local),
            "Qwen3.5-0.8B Q4_K_M \u00B7 Local");

        // Absent facts stamp nothing, so no surface invents a
        // model line for a reply nobody can attribute.
        expect("no entry, no stamp", ServedStamp.ofEntry(null), "");
        expect("routed stamp with no door name",
            ServedStamp.ofRoutedRemote("other/model-2", ""),
            "other/model-2");

        if (failures > 0) {
            System.out.println(failures + " FAILURES");
            System.exit(1);
        }
        System.out.println("ALL PASS");
    }
}
