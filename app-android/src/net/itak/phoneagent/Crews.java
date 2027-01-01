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
 * listed order; that order is the table order the crew
 * surfaces list members in. Who speaks in a crew
 * conversation is settled by the core's mention policy
 * (0.36.138, {@link #mentionPlan}): @mentions alone.
 * A Pro can belong to several crews at once. Membership
 * is not editing: nothing here ever opens or alters a
 * Pro.
 *
 * Thin Java face over the Rust crew roster and pull-in
 * core (pa-pals roster plus pa-crew-roster, Phase 22
 * addendum two, part 1: the master Pro list and crew
 * pull-ins).
 *
 * The master list: every Pro can see the roster of all
 * the Pros on the phone. A roster row carries name,
 * avatar, and description only (plus the id a pull-in
 * names its target by); a Pro's instructions, persona,
 * knowledge, and memory are never on the roster. The
 * roster is the same records the Pro list surface shows;
 * there is no second list. {@link #rosterBlock} is the
 * prompt block form: the text a Pro's prompt context
 * carries in crew work and in solo work alike.
 *
 * Pull-ins: a Pro in a crew may request that a named
 * outside Pro be pulled in. The named setting
 * crew_pull_in_mode governs the settle (see
 * {@link #configJson}): "ask" (the default) records the
 * request in the crew thread and waits for David's tap
 * through {@link #settlePullIn}; "auto" seats the Pro at
 * once. Requests, refusals, and joins are all recorded
 * in the crew thread; {@link #threadEvents} reads that
 * record back. A pulled-in Pro's memory of the crew
 * reaches from its join event onward; {@link #recallFloor}
 * answers that join point as an event sequence.
 *
 * Crew records and thread events ride the crews core's
 * real crew store and thread store behind the core seam
 * (the landing join in app-core's crew_link adapter):
 * pull-ins read and seat members on the same crew
 * records the editor writes, and their events are note
 * messages in the real crew thread. Nothing in this
 * face changed when the seam's backing store swapped.
 * Every native failure logs through the diag channel and
 * reads as an empty result instead of throwing. Pull-in
 * outcomes fire their Beacon pulse event (names only,
 * never thread content) through Core.nativePulse.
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

    /** One row of the master Pro list: identity basics
     *  only. There is deliberately no field here for a
     *  Pro's soul, memory, or knowledge. */
    public static final class RosterEntry {
        public String id = "";
        public String name = "";
        public String avatar = "";
        public String description = "";
    }

    /** One crew record as the pull-in machinery sees it:
     *  an id, a name, and member Pro ids in listed order. */
    public static final class CrewRecord {
        public String id = "";
        public String name = "";
        public final List<String> memberIds = new ArrayList<>();

        public boolean isMember(String proId) {
            return proId != null && memberIds.contains(proId);
        }

        /** This record in the core's JSON shape. */
        public String toJson() {
            try {
                JSONObject o = new JSONObject();
                o.put("id", id);
                o.put("name", name);
                JSONArray members = new JSONArray();
                for (String m : memberIds) members.put(m);
                o.put("members", members);
                return o.toString();
            } catch (Exception e) {
                diag("crews: crew record to JSON failed: " + e);
                return "";
            }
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


    /** One recorded line in a crew thread. */
    public static final class CrewEvent {
        public long seq;
        public String kind = "";
        public String actorId = "";
        public String targetId = "";
        public String text = "";
        public String reason = "";
        public long atMs;
    }

    /** The outcome of a pull-in request or settle call,
     *  in the core's words. {@code outcome} is one of
     *  "pending", "joined", "seated", "refusalRecorded",
     *  "noPending", or "refused"; {@code message} carries
     *  the plain words reason on the refused shapes;
     *  {@code event} carries the recorded thread event on
     *  the joined, seated, and refusalRecorded shapes. */
    public static final class PullInOutcome {
        public String outcome = "refused";
        public String message = "";
        public CrewEvent event;
        public String requesterId = "";
        public String targetId = "";
        public String reason = "";
    }

    private static native String nativeRosterJson();
    private static native String nativeRosterBlock(String viewerId);
    private static native String nativeCrewRosterConfigJson();
    private static native boolean nativeSaveCrewJson(String crewJson);
    private static native String nativeCrewJson(String crewId);
    private static native String nativeThreadEventsJson(String threadId);
    private static native String nativePendingPullInsJson(String threadId);
    private static native String nativeRequestPullIn(String crewId,
        String threadId, String requesterId, String targetId,
        String reason);
    private static native String nativeSettlePullIn(String crewId,
        String threadId, String targetId, boolean approve);
    private static native long nativeRecallFloor(String crewId,
        String threadId, String proId);

    private static void diag(String msg) {
        try {
            Core.nativeDiag(msg);
        } catch (Throwable ignored) {}
    }

    private static void pulse(String event) {
        if (event == null || event.isEmpty()) return;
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
     * The Pro library as the mention policy reads it:
     * every Pro on the phone (built-ins first, then user
     * Pros) as `{"roster":[{"id","name"}]}`, built from
     * the Pro state so the parse can match @names
     * against the whole library, members and outsiders
     * alike. Never throws.
     */
    public static String libraryJson(Pals.State pros) {
        try {
            JSONObject o = new JSONObject();
            JSONArray rows = new JSONArray();
            if (pros != null) {
                for (Pals.Pal p : pros.all()) {
                    JSONObject row = new JSONObject();
                    row.put("id", orEmpty(p.id));
                    row.put("name", orEmpty(p.name));
                    rows.put(row);
                }
            }
            o.put("roster", rows);
            return o.toString();
        } catch (Exception e) {
            diag("crews: library JSON failed: " + e);
            return "";
        }
    }

    /** One Pro a message addresses, in mention order:
     *  a member takes a turn; a non-member is a pull-in
     *  trigger for the driver to route. */
    public static final class Addressed {
        public String id = "";
        public boolean member;
    }

    /** The mention policy's plan for one message
     *  (0.36.138): the addressed Pros in mention order,
     *  and the Orchestrator's id when it answers under
     *  its exemption (David posted, nobody was
     *  @mentioned, and an Orchestrator sits in the
     *  crew); empty otherwise. */
    public static final class MentionPlan {
        public final List<Addressed> addressed = new ArrayList<>();
        public String orchestratorId = "";
    }

    /**
     * Who a message gives a turn to, settled by the
     * core's mention policy: @mentions alone. `authorId`
     * is {@link #SPEAKER_DAVID} for David's own message
     * or the speaking Pro's id for a reply (a Pro's
     * self-mention never comes back). An empty plan on
     * any failure; never throws.
     */
    public static MentionPlan mentionPlan(String crewJson,
                                          String libraryJson,
                                          String text,
                                          String authorId) {
        MentionPlan plan = new MentionPlan();
        try {
            String json = Core.nativeCrewMentionPlan(
                crewJson == null ? "" : crewJson,
                libraryJson == null ? "" : libraryJson,
                text == null ? "" : text,
                authorId == null ? "" : authorId);
            if (json == null || json.trim().isEmpty()) return plan;
            JSONObject o = new JSONObject(json.trim());
            JSONArray arr = o.optJSONArray("addressed");
            if (arr != null) {
                for (int i = 0; i < arr.length(); i++) {
                    JSONObject row = arr.optJSONObject(i);
                    if (row == null) continue;
                    Addressed a = new Addressed();
                    a.id = row.optString("id", "");
                    a.member = row.optBoolean("member", false);
                    if (!a.id.isEmpty()) plan.addressed.add(a);
                }
            }
            plan.orchestratorId = o.optString("orchestratorId", "");
            return plan;
        } catch (Throwable t) {
            diag("crews: mention plan failed: " + t);
            return new MentionPlan();
        }
    }

    /**
     * The crew table rules as a prompt block for one
     * speaking Pro's turn, built by the core's mention
     * policy from the crew JSON. An empty string on any
     * failure; never throws.
     */
    public static String rulesBlock(String crewJson,
                                    String speakerId) {
        try {
            String out = Core.nativeCrewRulesBlock(
                crewJson == null ? "" : crewJson,
                speakerId == null ? "" : speakerId);
            return out == null ? "" : out;
        } catch (Throwable t) {
            diag("crews: rules block failed: " + t);
            return "";
        }
    }

    /**
     * The master Pro list: every Pro on the phone, in
     * store order (built-ins first, then user Pros). An
     * empty list when the core answers nothing (setup not
     * run, or a roster switch off); never throws.
     */
    public static List<RosterEntry> roster() {
        List<RosterEntry> out = new ArrayList<>();
        try {
            String json = nativeRosterJson();
            if (json == null || json.isEmpty()) return out;
            JSONArray rows = new JSONObject(json).optJSONArray("roster");
            if (rows == null) return out;
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row == null) continue;
                RosterEntry e = new RosterEntry();
                e.id = row.optString("id", "");
                e.name = row.optString("name", "");
                e.avatar = row.optString("avatar", "");
                e.description = row.optString("description", "");
                out.add(e);
            }
        } catch (Throwable t) {
            diag("crews: roster read failed, degrading: " + t);
        }
        return out;
    }

    /**
     * The roster as a prompt block for the named Pro: the
     * text that rides a Pro's prompt context in solo and
     * crew work. An empty string when no roster is in
     * force; never throws.
     */
    public static String rosterBlock(String viewerId) {
        try {
            String out = nativeRosterBlock(orEmpty(viewerId));
            return out == null ? "" : out;
        } catch (Throwable t) {
            diag("crews: roster block failed, degrading: " + t);
            return "";
        }
    }

    /**
     * The crew roster settings in force, as the core's
     * JSON: {"pullInMode", "rosterEnabled",
     * "reasonMaxChars", "pendingMaxPerCrew"}. An empty
     * string on failure; never throws.
     */
    public static String configJson() {
        try {
            String out = nativeCrewRosterConfigJson();
            return out == null ? "" : out;
        } catch (Throwable t) {
            diag("crews: config read failed, degrading: " + t);
            return "";
        }
    }

    /** Save one crew record through the core. True when
     *  the record landed; never throws. */
    public static boolean saveCrew(CrewRecord crew) {
        if (crew == null || crew.id.isEmpty()) {
            diag("crews: crew save refused, no crew or no id");
            return false;
        }
        try {
            return nativeSaveCrewJson(crew.toJson());
        } catch (Throwable t) {
            diag("crews: crew save failed, degrading: " + t);
            return false;
        }
    }

    /** One crew record by id, or null when no crew
     *  carries it; never throws. */
    public static CrewRecord crew(String crewId) {
        try {
            String json = nativeCrewJson(orEmpty(crewId));
            if (json == null || json.isEmpty()) return null;
            JSONObject o = new JSONObject(json);
            CrewRecord c = new CrewRecord();
            c.id = o.optString("id", "");
            c.name = o.optString("name", "");
            JSONArray members = o.optJSONArray("members");
            if (members != null) {
                for (int i = 0; i < members.length(); i++) {
                    c.memberIds.add(members.optString(i, ""));
                }
            }
            return c;
        } catch (Throwable t) {
            diag("crews: crew read failed, degrading: " + t);
            return null;
        }
    }

    /** The recorded events of one crew thread, oldest
     *  first; never throws. */
    public static List<CrewEvent> threadEvents(String threadId) {
        List<CrewEvent> out = new ArrayList<>();
        try {
            String json = nativeThreadEventsJson(orEmpty(threadId));
            if (json == null || json.isEmpty()) return out;
            JSONArray rows = new JSONObject(json).optJSONArray("events");
            if (rows == null) return out;
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row != null) out.add(parseEvent(row));
            }
        } catch (Throwable t) {
            diag("crews: thread events read failed, degrading: " + t);
        }
        return out;
    }

    /** The pull-in requests still waiting for David's tap
     *  in one crew thread, as raw core JSON objects in the
     *  pending shape ({"requesterId", "targetId", "reason",
     *  "seq", "atMs"}); never throws. */
    public static List<JSONObject> pendingPullIns(String threadId) {
        List<JSONObject> out = new ArrayList<>();
        try {
            String json = nativePendingPullInsJson(orEmpty(threadId));
            if (json == null || json.isEmpty()) return out;
            JSONArray rows = new JSONObject(json).optJSONArray("pending");
            if (rows == null) return out;
            for (int i = 0; i < rows.length(); i++) {
                JSONObject row = rows.optJSONObject(i);
                if (row != null) out.add(row);
            }
        } catch (Throwable t) {
            diag("crews: pending pull-ins read failed, degrading: " + t);
        }
        return out;
    }

    /**
     * Raise a pull-in request: a crew member asks that a
     * named outside Pro join, for a reason. Under ask mode
     * the outcome is "pending" and the request waits for
     * {@link #settlePullIn}; under auto mode the outcome
     * is "joined" at once. A validation refusal answers
     * "refused" with the reason in {@code message} and
     * records nothing. Never throws.
     */
    public static PullInOutcome requestPullIn(String crewId,
            String threadId, String requesterId, String targetId,
            String reason) {
        try {
            String json = nativeRequestPullIn(orEmpty(crewId),
                orEmpty(threadId), orEmpty(requesterId),
                orEmpty(targetId), orEmpty(reason));
            return parseOutcome(json);
        } catch (Throwable t) {
            diag("crews: pull-in request failed, degrading: " + t);
            PullInOutcome o = new PullInOutcome();
            o.message = "The pull-in request could not be raised.";
            return o;
        }
    }

    /**
     * David's tap on a waiting pull-in request: approval
     * seats the Pro and records the join ("seated");
     * refusal records the refusal in the thread
     * ("refusalRecorded"), so the crew sees the answer in
     * the conversation. Never throws.
     */
    public static PullInOutcome settlePullIn(String crewId,
            String threadId, String targetId, boolean approve) {
        try {
            String json = nativeSettlePullIn(orEmpty(crewId),
                orEmpty(threadId), orEmpty(targetId), approve);
            return parseOutcome(json);
        } catch (Throwable t) {
            diag("crews: pull-in settle failed, degrading: " + t);
            PullInOutcome o = new PullInOutcome();
            o.message = "The pull-in could not be settled.";
            return o;
        }
    }

    /**
     * The first crew thread event sequence this Pro may
     * recall from in this crew: its join point, 0 for a
     * founding member, or -1 when the Pro is not a member
     * and reaches nothing of the crew. Never throws.
     */
    public static long recallFloor(String crewId, String threadId,
            String proId) {
        try {
            return nativeRecallFloor(orEmpty(crewId),
                orEmpty(threadId), orEmpty(proId));
        } catch (Throwable t) {
            diag("crews: recall floor failed, degrading: " + t);
            return -1;
        }
    }

    private static CrewEvent parseEvent(JSONObject row) {
        CrewEvent e = new CrewEvent();
        e.seq = row.optLong("seq", 0);
        e.kind = row.optString("kind", "");
        e.actorId = row.optString("actorId", "");
        e.targetId = row.optString("targetId", "");
        e.text = row.optString("text", "");
        e.reason = row.optString("reason", "");
        e.atMs = row.optLong("atMs", 0);
        return e;
    }

    private static PullInOutcome parseOutcome(String json) {
        PullInOutcome o = new PullInOutcome();
        if (json == null || json.isEmpty()) {
            o.message = "The core answered nothing.";
            return o;
        }
        try {
            JSONObject r = new JSONObject(json);
            o.outcome = r.optString("outcome", "refused");
            o.message = r.optString("message", "");
            JSONObject event = r.optJSONObject("event");
            if (event != null) o.event = parseEvent(event);
            JSONObject request = r.optJSONObject("request");
            if (request != null) {
                o.requesterId = request.optString("requesterId", "");
                o.targetId = request.optString("targetId", "");
                o.reason = request.optString("reason", "");
            }
            pulse(r.optString("pulse", ""));
        } catch (Exception e) {
            diag("crews: pull-in outcome parse failed: " + e);
            o.message = "The pull-in outcome could not be read.";
        }
        return o;
    }
}
