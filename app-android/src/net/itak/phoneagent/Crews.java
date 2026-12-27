package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * Thin Java face over the Rust crew store (Phase 22).
 * All persistence logic (file layout, validation, atomic
 * writes) lives in the Rust core (pa-crews); this class
 * only parses the JSON the core hands back into Crew
 * holders, serializes holders for save, and makes sure a
 * native failure logs through the diag channel and reads
 * as an empty or failed result instead of throwing.
 *
 * A Crew is a named group of two or more Pros. The
 * record holds its name and its member Pro ids in
 * listed order; that order is the table order the
 * exchange driver uses for unaddressed turns. A Pro can
 * belong to several crews at once. Membership is not
 * editing: nothing here ever opens or alters a Pro.
 */
public final class Crews {

    /** Speaker id stored on David's own crew messages. */
    public static final String SPEAKER_DAVID = "david";

    private Crews() {}

    /** One Crew. Fields are public and mutable so the
     *  crew surface can fill a holder and save it back. */
    public static final class Crew {
        public String id = "";
        public String name = "";
        /** Member Pro ids, in listed (table) order. */
        public final List<String> memberIds = new ArrayList<>();
        public long createdMs = 0L;
        public long updatedMs = 0L;

        public boolean isMember(String proId) {
            return proId != null && memberIds.contains(proId);
        }
    }

    /** The full Crews state: every crew, in stored order. */
    public static final class State {
        public final List<Crew> crews = new ArrayList<>();

        /** The crew with this id, or null. */
        public Crew find(String id) {
            if (id == null || id.isEmpty()) return null;
            for (Crew c : crews) {
                if (id.equals(c.id)) return c;
            }
            return null;
        }
    }

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    private static void pulse(String event) {
        try {
            Core.nativePulse(event);
        } catch (Throwable ignored) {}
    }

    private static String orEmpty(String s) {
        return s == null ? "" : s;
    }

    /**
     * The full Crews state, loaded through the core. An
     * empty state on any failure, with the reason logged.
     */
    public static State load(Context ctx) {
        State st = new State();
        try {
            String json = Core.nativeCrewsData();
            if (json == null || json.trim().isEmpty()) {
                diag("crews: the core returned no Crews state");
                return st;
            }
            JSONObject o = new JSONObject(json.trim());
            JSONArray arr = o.optJSONArray("crews");
            if (arr != null) {
                for (int i = 0; i < arr.length(); i++) {
                    JSONObject co = arr.optJSONObject(i);
                    if (co != null) st.crews.add(parseCrew(co));
                }
            }
        } catch (Exception e) {
            diag("crews: state read failed: " + e);
            return new State();
        }
        return st;
    }

    private static Crew parseCrew(JSONObject o) {
        Crew c = new Crew();
        c.id = o.optString("id", "");
        c.name = o.optString("name", "");
        JSONArray members = o.optJSONArray("memberIds");
        if (members != null) {
            for (int i = 0; i < members.length(); i++) {
                String id = members.optString(i, "");
                if (!id.isEmpty()) c.memberIds.add(id);
            }
        }
        c.createdMs = o.optLong("createdMs", 0L);
        c.updatedMs = o.optLong("updatedMs", 0L);
        return c;
    }

    private static JSONObject toJson(Crew c) throws Exception {
        JSONObject o = new JSONObject();
        o.put("id", orEmpty(c.id));
        o.put("name", orEmpty(c.name));
        JSONArray members = new JSONArray();
        for (String id : c.memberIds) members.put(orEmpty(id));
        o.put("memberIds", members);
        JSONArray joins = new JSONArray();
        long now = System.currentTimeMillis();
        for (String id : c.memberIds) {
            JSONObject j = new JSONObject();
            j.put("proId", orEmpty(id));
            j.put("joinedMs", c.createdMs > 0 ? c.createdMs : now);
            j.put("source", "editor");
            joins.put(j);
        }
        o.put("joins", joins);
        o.put("createdMs", c.createdMs);
        o.put("updatedMs", c.updatedMs);
        return o;
    }

    /**
     * Persist a full state through the core. True when
     * the core stored it; the core refuses a crew that
     * fails validation or names a Pro that does not
     * exist, and logs the reason.
     */
    public static boolean persist(Context ctx, State st) {
        try {
            JSONObject o = new JSONObject();
            JSONArray crews = new JSONArray();
            for (Crew c : st.crews) crews.put(toJson(c));
            o.put("crews", crews);
            boolean ok = Core.nativeSaveCrewsData(o.toString());
            if (!ok) diag("crews: the core refused a Crews save");
            if (ok) pulse("crew_saved");
            return ok;
        } catch (Exception e) {
            diag("crews: save failed: " + e);
            return false;
        }
    }

    /**
     * Create one crew from a name and member Pro ids, in
     * listed order, and persist the state. Returns the
     * new crew, or null when the save was refused (the
     * reason is in the diagnostic log).
     */
    public static Crew create(Context ctx, String name,
                              List<String> memberIds) {
        State st = load(ctx);
        long now = System.currentTimeMillis();
        Crew c = new Crew();
        c.id = "c" + now;
        c.name = name == null ? "" : name.trim();
        if (memberIds != null) c.memberIds.addAll(memberIds);
        c.createdMs = now;
        c.updatedMs = now;
        st.crews.add(c);
        if (!persist(ctx, st)) return null;
        pulse("crew_created");
        return c;
    }

    /**
     * Replace one crew's name and membership (the crew
     * editor's save and the reorder road), and persist.
     * Membership edits touch the crew record only; no
     * Pro is opened or altered.
     */
    public static boolean update(Context ctx, Crew crew) {
        if (crew == null) return false;
        State st = load(ctx);
        for (int i = 0; i < st.crews.size(); i++) {
            if (crew.id.equals(st.crews.get(i).id)) {
                crew.updatedMs = System.currentTimeMillis();
                st.crews.set(i, crew);
                return persist(ctx, st);
            }
        }
        diag("crews: update found no crew " + crew.id);
        return false;
    }

    /**
     * Delete one crew: the crew record goes, and every
     * crew thread that belongs to it goes with it (the
     * Phase 22 Step 2 rule). The Pros and their solo
     * threads are untouched. True when the record save
     * landed.
     */
    public static boolean delete(Context ctx, Crew crew) {
        if (crew == null) return false;
        State st = load(ctx);
        boolean removed = st.crews.removeIf(
            c -> crew.id.equals(c.id));
        if (!removed) {
            diag("crews: delete found no crew " + crew.id);
            return false;
        }
        if (!persist(ctx, st)) return false;
        for (ChatStore.ThreadData t : ChatStore.list(ctx)) {
            if (ChatStore.isCrew(t) && crew.id.equals(t.crewId)) {
                ChatStore.delete(ctx, t.id);
            }
        }
        pulse("crew_deleted");
        return true;
    }

    /**
     * The crew JSON the core's next-speaker seam reads:
     * the crew record plus a `memberNames` object mapping
     * each member id to its display name, built from the
     * Pro state, so addressing can match names while the
     * record itself carries ids only.
     */
    public static String crewJsonForDriver(Context ctx, Crew crew,
                                           Pals.State pros) {
        try {
            JSONObject o = toJson(crew);
            JSONObject names = new JSONObject();
            if (pros != null) {
                for (String id : crew.memberIds) {
                    Pals.Pal p = pros.find(id);
                    names.put(id, p == null ? id : orEmpty(p.name));
                }
            }
            o.put("memberNames", names);
            return o.toString();
        } catch (Exception e) {
            diag("crews: driver JSON failed: " + e);
            return "";
        }
    }

    /**
     * Who speaks next in a crew exchange, settled by the
     * core's exchange rules: the Pro addressed by name in
     * `lastText` speaks next, else the next member in
     * listed order who has not spoken since the last
     * David message. An empty string is the natural
     * close. Names outside the crew never resolve, which
     * is the isolation rule. Never throws.
     */
    public static String nextSpeaker(String crewJson,
                                     List<String> spokenIds,
                                     String lastText,
                                     String lastSpeaker) {
        try {
            JSONArray spoken = new JSONArray();
            if (spokenIds != null) {
                for (String id : spokenIds) spoken.put(orEmpty(id));
            }
            String out = Core.nativeCrewNextSpeaker(
                crewJson == null ? "" : crewJson,
                spoken.toString(),
                lastText == null ? "" : lastText,
                lastSpeaker == null ? "" : lastSpeaker);
            return out == null ? "" : out;
        } catch (Throwable t) {
            diag("crews: next speaker failed: " + t);
            return "";
        }
    }
}
