package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;
import java.util.TimeZone;

/**
 * The Standing jobs surface (Phase 21 step 3): every
 * standing job with its schedule in plain words, its last
 * outcome, and its next due time, plus the acts the user
 * takes on his own jobs: pause, resume, and delete. Those
 * acts need no approval and are recorded in the job
 * store.
 *
 * Creation comes in the MyCo shape: say the job in plain
 * words ("every Monday at 8, check my week") and the task
 * becomes a new playbook, written through the existing
 * playbook save path, with the job pointing at it. A job
 * can also be built on an existing playbook picked from
 * the catalog, with the days and time picked in a dialog.
 * A job's body is always a playbook; there is no second
 * job format.
 *
 * Jobs run only when the app runs: a job that comes due
 * starts on the next opening as an ordinary run, and the
 * empty state and the header note say so plainly. Nothing
 * here promises background execution.
 */
public class JobsActivity extends Activity {

    private LinearLayout listCol;
    private EditText wordsBox;
    private TextView notice;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        StandingJobs.refreshOutcomes(this);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        root.addView(BackBar.build(this, "Standing jobs", UiTheme.COLOR_TEXT));
        root.addView(buildCreateCard(), wrapLp(UiTheme.GAP));

        notice = UiTheme.text(this, UiTheme.TEXT_SMALL, UiTheme.COLOR_WARNING, false);
        notice.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_WARNING_BG, UiTheme.RADIUS_CARD));
        int np = UiTheme.dp(this, UiTheme.PAD_CARD);
        notice.setPadding(np, np, np, np);
        notice.setVisibility(View.GONE);
        root.addView(notice, wrapLp(UiTheme.GAP));

        ScrollView scroll = new ScrollView(this);
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f);
        slp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        scroll.setLayoutParams(slp);
        listCol = new LinearLayout(this);
        listCol.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(listCol);
        root.addView(scroll);

        setContentView(root);
        rebuildList();
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (listCol != null) {
            StandingJobs.refreshOutcomes(this);
            rebuildList();
        }
    }

    private LinearLayout.LayoutParams wrapLp(int topGap) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        if (topGap > 0) lp.topMargin = UiTheme.dp(this, topGap);
        return lp;
    }

    // ---- Creation -------------------------------------------

    private LinearLayout buildCreateCard() {
        LinearLayout card = new LinearLayout(this);
        card.setOrientation(LinearLayout.VERTICAL);
        card.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
        int p = UiTheme.dp(this, UiTheme.PAD_CARD);
        card.setPadding(p, p, p, p);

        TextView head = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        head.setText("New standing job");
        card.addView(head);

        TextView hint = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        hint.setText("Say it in plain words: every Monday at 8, "
            + "check my week and tell me what is waiting. The task "
            + "becomes a playbook the job runs on that schedule.");
        card.addView(hint, wrapLp(4));

        wordsBox = new EditText(this);
        wordsBox.setHint("every Monday at 8, check my week");
        wordsBox.setTextColor(UiTheme.COLOR_TEXT);
        wordsBox.setHintTextColor(UiTheme.COLOR_MUTED);
        wordsBox.setTextSize(UiTheme.TEXT_BODY);
        wordsBox.setBackgroundColor(android.graphics.Color.TRANSPARENT);
        card.addView(wordsBox, wrapLp(UiTheme.GAP));

        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER_VERTICAL);
        TextView add = actionButton("Add job", true);
        add.setOnClickListener(v -> createFromWords());
        row.addView(add);
        TextView pick = actionButton("Pick a playbook", false);
        pick.setOnClickListener(v -> pickPlaybook());
        LinearLayout.LayoutParams plp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        plp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        pick.setLayoutParams(plp);
        row.addView(pick);
        card.addView(row, wrapLp(UiTheme.GAP));
        return card;
    }

    private TextView actionButton(String label, boolean primary) {
        TextView b = UiTheme.text(this, UiTheme.TEXT_BODY,
            primary ? UiTheme.COLOR_ON_ACCENT : UiTheme.COLOR_TEXT, true);
        b.setText(label);
        b.setBackground(UiTheme.pill(this,
            primary ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_SELECT_SLATE));
        int ph = UiTheme.dp(this, 14);
        int pv = UiTheme.dp(this, 8);
        b.setPadding(ph, pv, ph, pv);
        return b;
    }

    private void showNotice(String text) {
        if (text == null || text.isEmpty()) {
            notice.setVisibility(View.GONE);
            return;
        }
        notice.setText(text);
        notice.setVisibility(View.VISIBLE);
    }

    /** Create a job from the plain-words field: parse the
     *  words, write the task as a new playbook through the
     *  existing save path, then create the job pointing at
     *  it. Any refusal shows in the plain notice box. */
    private void createFromWords() {
        String words = wordsBox.getText() == null
            ? "" : wordsBox.getText().toString().trim();
        try {
            JSONObject parsed = new JSONObject(Core.nativeJobsParseWords(words));
            if (!parsed.optBoolean("ok", false)) {
                showNotice(parsed.optString("reason",
                    "Those words could not be read as a job."));
                return;
            }
            String task = parsed.optString("task", "");
            String slug = parsed.optString("playbook_name", "");
            String skillText = "---\nname: " + slug
                + "\ndescription: Standing job task: " + task
                + "\ncategory: general\n---\n\n# " + task
                + "\n\n## When to use\n- When this standing job comes due.\n"
                + "\n## Procedure\n1. " + task + "\n"
                + "\n## Verification\n- Report what you found, plainly.\n";
            JSONObject saved = new JSONObject(Core.nativeSkillsSaveUser(skillText));
            if (!saved.optBoolean("ok", false)) {
                showNotice(saved.optString("error",
                    "The playbook for this job could not be written."));
                return;
            }
            String savedName = saved.optString("name", slug);
            JSONObject created = new JSONObject(Core.nativeJobsCreateWords(
                words, savedName, System.currentTimeMillis()));
            if (!created.optBoolean("ok", false)) {
                showNotice(created.optString("reason",
                    "The job could not be created."));
                return;
            }
            pulse(created.optString("event", ""));
            showNotice("Job added: " + created.optString("name", "")
                + ", " + created.optString("schedule_words", "") + ".");
            wordsBox.setText("");
            rebuildList();
        } catch (Throwable e) {
            showNotice("The job could not be created. " + e.getMessage());
        }
    }

    /** Pick an existing playbook from the catalog, then
     *  pick its days and time, and create the job on it. */
    private void pickPlaybook() {
        final List<String> names = new ArrayList<>();
        final List<String> sources = new ArrayList<>();
        try {
            JSONObject catalog = new JSONObject(Core.nativeSkillsCatalogJson());
            JSONArray skills = catalog.optJSONArray("skills");
            if (skills != null) {
                for (int i = 0; i < skills.length(); i++) {
                    JSONObject s = skills.optJSONObject(i);
                    if (s == null) continue;
                    names.add(s.optString("name", ""));
                    sources.add(s.optString("source", "user"));
                }
            }
        } catch (Throwable ignored) { }
        if (names.isEmpty()) {
            showNotice("No playbooks are available to pick yet.");
            return;
        }
        new AlertDialog.Builder(this)
            .setTitle("Pick a playbook")
            .setItems(names.toArray(new String[0]), (d, which) ->
                pickSchedule(names.get(which), sources.get(which)))
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void pickSchedule(final String playbook, final String source) {
        final String[] dayLabels = {
            "Every day", "Monday", "Tuesday", "Wednesday",
            "Thursday", "Friday", "Saturday", "Sunday"};
        new AlertDialog.Builder(this)
            .setTitle("When should it run?")
            .setItems(dayLabels, (d, which) -> pickTime(playbook, source, which))
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void pickTime(final String playbook, final String source,
                          final int dayChoice) {
        final EditText timeBox = new EditText(this);
        timeBox.setHint("8:00");
        timeBox.setText("8:00");
        timeBox.setTextColor(UiTheme.COLOR_TEXT);
        timeBox.setHintTextColor(UiTheme.COLOR_MUTED);
        new AlertDialog.Builder(this)
            .setTitle("At what time?")
            .setView(timeBox)
            .setPositiveButton("Add job", (d, which) -> {
                String t = timeBox.getText() == null
                    ? "" : timeBox.getText().toString().trim();
                long minute = parseClock(t);
                if (minute < 0) {
                    showNotice("The time could not be read. Use an hour "
                        + "like 8:00 or 20:30.");
                    return;
                }
                String kind = dayChoice == 0 ? "daily" : "weekly";
                String days = dayChoice == 0 ? "" : String.valueOf(dayChoice - 1);
                try {
                    JSONObject created = new JSONObject(
                        Core.nativeJobsCreateForPlaybook(playbook, playbook,
                            sourceWord(source), kind, minute, days,
                            System.currentTimeMillis()));
                    if (!created.optBoolean("ok", false)) {
                        showNotice(created.optString("reason",
                            "The job could not be created."));
                        return;
                    }
                    pulse(created.optString("event", ""));
                    showNotice("Job added: " + playbook + ", "
                        + created.optString("schedule_words", "") + ".");
                    rebuildList();
                } catch (Throwable e) {
                    showNotice("The job could not be created. " + e.getMessage());
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    /** "8:00", "8", or "20:30" to a minute of day, or -1. */
    private static long parseClock(String t) {
        try {
            String[] parts = t.split(":");
            int hour = Integer.parseInt(parts[0].trim());
            int minute = parts.length > 1 ? Integer.parseInt(parts[1].trim()) : 0;
            if (hour < 0 || hour > 23 || minute < 0 || minute > 59) return -1;
            return hour * 60L + minute;
        } catch (Throwable e) {
            return -1;
        }
    }

    /** Catalog source word to the store's source word. */
    private static String sourceWord(String source) {
        if ("built_in".equals(source)) return "bundled";
        if ("project".equals(source)) return "workspace";
        return "user";
    }

    private void pulse(String event) {
        if (event == null || event.isEmpty()) return;
        try { Core.nativePulse(event); } catch (Throwable ignored) { }
    }

    // ---- The list -------------------------------------------

    private void rebuildList() {
        listCol.removeAllViews();
        long now = System.currentTimeMillis();
        long offset = TimeZone.getDefault().getOffset(now) / 1000L;
        JSONObject state;
        try {
            state = new JSONObject(Core.nativeJobsStateJson(now, offset));
        } catch (Throwable e) {
            TextView err = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            err.setText("The jobs list could not be read.");
            listCol.addView(err, wrapLp(UiTheme.GAP));
            return;
        }
        if (!state.optBoolean("enabled", true)) {
            TextView off = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            off.setText("Standing jobs are turned off in settings.");
            listCol.addView(off, wrapLp(UiTheme.GAP));
        }
        JSONArray jobs = state.optJSONArray("jobs");
        if (jobs == null || jobs.length() == 0) {
            TextView empty = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            empty.setText("No standing jobs yet. Add one above in plain "
                + "words, and it will run when it comes due, the next "
                + "time the app is open. Jobs run only while the app "
                + "runs; nothing runs in the background.");
            listCol.addView(empty, wrapLp(UiTheme.GAP));
            return;
        }
        for (int i = 0; i < jobs.length(); i++) {
            JSONObject job = jobs.optJSONObject(i);
            if (job != null) listCol.addView(jobRow(job), wrapLp(UiTheme.GAP));
        }
    }

    private LinearLayout jobRow(final JSONObject job) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.VERTICAL);
        row.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
        int p = UiTheme.dp(this, UiTheme.PAD_CARD);
        row.setPadding(p, p, p, p);

        final String id = job.optString("id", "");
        boolean enabled = job.optBoolean("enabled", true);

        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        name.setText(job.optString("name", ""));
        row.addView(name);

        TextView schedule = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        schedule.setText(job.optString("schedule_words", "")
            + "  -  playbook " + job.optString("playbook_name", ""));
        row.addView(schedule, wrapLp(2));

        String outcome = job.optString("last_outcome", "Not run yet");
        if (job.optBoolean("last_late", false)) {
            outcome += " (ran late: the app was closed at its due time)";
        }
        TextView last = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        last.setText("Last run: " + outcome);
        row.addView(last, wrapLp(2));

        TextView next = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        next.setText(enabled
            ? "Next due: " + job.optString("next_due_words", "")
            : "Paused");
        row.addView(next, wrapLp(2));

        LinearLayout acts = new LinearLayout(this);
        acts.setOrientation(LinearLayout.HORIZONTAL);
        acts.setGravity(Gravity.CENTER_VERTICAL);
        if (enabled) {
            TextView pause = actionButton("Pause", false);
            pause.setOnClickListener(v -> actOnJob(
                Core.nativeJobsPause(id, System.currentTimeMillis())));
            acts.addView(pause);
        } else {
            TextView resume = actionButton("Resume", false);
            resume.setOnClickListener(v -> actOnJob(
                Core.nativeJobsResume(id, System.currentTimeMillis())));
            acts.addView(resume);
        }
        TextView delete = actionButton("Delete", false);
        LinearLayout.LayoutParams dlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        dlp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        delete.setLayoutParams(dlp);
        delete.setOnClickListener(v -> new AlertDialog.Builder(this)
            .setTitle("Delete this job?")
            .setMessage(job.optString("name", "")
                + " will stop running on its schedule. "
                + "The deletion is recorded in the job store.")
            .setPositiveButton("Delete", (d, which) -> actOnJob(
                Core.nativeJobsDelete(id, System.currentTimeMillis())))
            .setNegativeButton("Cancel", null)
            .show());
        acts.addView(delete);

        String threadId = job.optString("last_thread_id", "");
        if (!threadId.isEmpty()) {
            TextView open = actionButton("Open last run", false);
            LinearLayout.LayoutParams olp = new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
            olp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
            open.setLayoutParams(olp);
            open.setOnClickListener(v -> {
                android.content.Intent i = new android.content.Intent(
                    this, MainActivity.class);
                i.putExtra(MainActivity.EXTRA_THREAD_ID, threadId);
                startActivity(i);
            });
            acts.addView(open);
        }
        row.addView(acts, wrapLp(UiTheme.GAP));
        return row;
    }

    /** Apply a pause, resume, or delete answer: pulse its
     *  event, show any refusal plainly, rebuild. */
    private void actOnJob(String json) {
        try {
            JSONObject r = new JSONObject(json);
            if (!r.optBoolean("ok", false)) {
                showNotice(r.optString("reason", "That could not be done."));
                return;
            }
            pulse(r.optString("event", ""));
            showNotice("");
            rebuildList();
        } catch (Throwable e) {
            showNotice("That could not be done. " + e.getMessage());
        }
    }
}
