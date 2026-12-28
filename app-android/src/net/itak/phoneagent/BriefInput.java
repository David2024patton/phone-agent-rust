package net.itak.phoneagent;

import android.content.Context;

import org.json.JSONArray;
import org.json.JSONObject;

import java.text.SimpleDateFormat;
import java.util.Calendar;
import java.util.Date;
import java.util.Locale;

/**
 * The morning brief's shell seam (Phase 21 step 2): the
 * fact gathering and the native calls for the brief card
 * on the Assistant home.
 *
 * The assembly itself lives in the Rust core
 * (core/29-brief, behind Core.nativeBriefJson). This
 * class only gathers what the brief reads, from stores
 * that already exist, exactly as the spec bounds it:
 *
 * - the run records, from RunStore (finished and
 *   interrupted runs, and the records parked waiting,
 *   which are the open approval asks from
 *   core/12-approvals, are both read out of that one
 *   document by the core);
 * - the active Pro's name and starters, from Pals (the
 *   brief speaks in the active Pro's name, and the
 *   Pro's starters ride under the brief);
 * - the playbook names, from the skills catalog (the
 *   pre Step 3 standing jobs source: the brief reads
 *   the playbook list and reports none scheduled,
 *   through the core's schedule interface).
 *
 * The local date and the local minutes of day ride in
 * the input document because the core is clock free: it
 * never reads a clock, it is told what day and time it
 * is here. Every failure in this seam logs through the
 * diag channel in plain words and answers "no brief",
 * never an exception to the home screen.
 */
public final class BriefInput {
    private BriefInput() {}

    /** One parsed brief answer from the core. */
    public static final class BriefData {
        public String date = "";
        public String palName = "";
        public final java.util.List<String> lines =
            new java.util.ArrayList<String>();
        public String speechText = "";
        public final java.util.List<String> starters =
            new java.util.ArrayList<String>();
        public boolean empty;
    }

    private static void diag(String msg) {
        try { Core.nativeDiag(msg); } catch (Throwable ignored) {}
    }

    /** The input document for one brief call, gathered
     *  fresh from the stores at call time. */
    public static JSONObject gather(Context ctx) {
        JSONObject doc = new JSONObject();
        try {
            long now = System.currentTimeMillis();
            doc.put("nowMs", now);
            Calendar cal = Calendar.getInstance();
            cal.setTimeInMillis(now);
            doc.put("date", new SimpleDateFormat("yyyy-MM-dd",
                Locale.US).format(new Date(now)));
            doc.put("minutesOfDay",
                cal.get(Calendar.HOUR_OF_DAY) * 60
                    + cal.get(Calendar.MINUTE));
            Pals.Pal pal = null;
            try {
                pal = Pals.active(ctx);
            } catch (Throwable t) {
                diag("brief: active Pro read failed ("
                    + t.getClass().getSimpleName() + ")");
            }
            doc.put("palName", pal == null ? "" : pal.name);
            JSONArray starters = new JSONArray();
            if (pal != null && pal.starters != null) {
                for (String s : pal.starters) {
                    if (s != null && !s.trim().isEmpty()) {
                        starters.put(s);
                    }
                }
            }
            doc.put("starters", starters);
            doc.put("records", RunStore.allRecords(ctx));
            doc.put("playbooks", playbookNames(ctx));
        } catch (Exception e) {
            diag("brief: input gather failed ("
                + e.getClass().getSimpleName() + ")");
        }
        return doc;
    }

    /** Playbook names from the skills catalog, the
     *  brief's standing jobs source before the Step 3
     *  schedule store exists. An unreadable catalog reads
     *  as an empty list, with a diag line. */
    private static JSONArray playbookNames(Context ctx) {
        JSONArray names = new JSONArray();
        try {
            SkillsKey.open(ctx);
            String json = Core.nativeSkillsCatalogJson();
            if (json == null || json.isEmpty()) return names;
            JSONArray skills = new JSONObject(json)
                .optJSONArray("skills");
            if (skills == null) return names;
            for (int i = 0; i < skills.length(); i++) {
                JSONObject s = skills.optJSONObject(i);
                if (s == null) continue;
                String name = s.optString("name", "");
                if (!name.isEmpty()) names.put(name);
            }
        } catch (Throwable t) {
            diag("brief: playbook list read failed ("
                + t.getClass().getSimpleName() + ")");
        }
        return names;
    }

    /** Today's brief, or null when the core says no
     *  brief is shown (switch off, time not reached, or
     *  an unreadable input). */
    public static BriefData todaysBrief(Context ctx) {
        return call(ctx, false);
    }

    /** The named reassembly action: a fresh brief from
     *  the current stores, saved over today's by the
     *  core. Wired to the card's Rebuild brief action;
     *  nothing calls this on a timer or a refresh. */
    public static BriefData rebuildBrief(Context ctx) {
        return call(ctx, true);
    }

    private static BriefData call(Context ctx, boolean rebuild) {
        try {
            String json = rebuild
                ? Core.nativeBriefRebuildJson(
                    gather(ctx).toString())
                : Core.nativeBriefJson(gather(ctx).toString());
            if (json == null || json.isEmpty()) return null;
            JSONObject o = new JSONObject(json);
            if (!o.optBoolean("show", false)) {
                String reason = o.optString("reason", "");
                if (!reason.isEmpty()) diag("brief: " + reason);
                return null;
            }
            BriefData data = new BriefData();
            data.date = o.optString("date", "");
            data.palName = o.optString("palName", "");
            data.speechText = o.optString("speechText", "");
            data.empty = o.optBoolean("empty", false);
            JSONArray lines = o.optJSONArray("lines");
            if (lines != null) {
                for (int i = 0; i < lines.length(); i++) {
                    data.lines.add(lines.optString(i, ""));
                }
            }
            JSONArray starters = o.optJSONArray("starters");
            if (starters != null) {
                for (int i = 0; i < starters.length(); i++) {
                    String s = starters.optString(i, "");
                    if (!s.isEmpty()) data.starters.add(s);
                }
            }
            return data;
        } catch (Throwable t) {
            diag("brief: native call failed ("
                + t.getClass().getSimpleName() + ")");
            return null;
        }
    }
}
