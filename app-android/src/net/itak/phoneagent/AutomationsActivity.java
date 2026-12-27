package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.os.Bundle;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.text.SimpleDateFormat;
import java.util.ArrayList;
import java.util.Date;
import java.util.List;
import java.util.Locale;
import java.util.TimeZone;

/**
 * The Scheduled automations surface (parity KG35): every
 * saved workflow with its steps, its schedule in plain
 * words, and its last run outcome, plus the run history
 * with each run's per-step outcomes, and the acts the
 * user takes on his own workflows: run now, edit, pause,
 * resume, and delete. Those acts need no approval and
 * are recorded in the workflow store.
 *
 * A workflow is a name, an ordered list of steps (a
 * prompt, a playbook picked from the catalog, or a check
 * command with its attempts), and one schedule: manual
 * only, once, every hour, daily, or weekly. Creation and
 * editing walk the same dialog chain: name, then steps
 * added one at a time, then the schedule.
 *
 * Workflows run only when the app runs: a workflow that
 * comes due starts on the next opening as a sequence of
 * ordinary agent runs, one per step, each under the
 * approvals ladder. The header note says so plainly.
 * Nothing here promises background execution.
 */
public class AutomationsActivity extends Activity {

    private LinearLayout listCol;
    private TextView notice;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        root.addView(BackBar.build(this, "Scheduled automations", UiTheme.COLOR_TEXT));

        TextView header = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        header.setText("A workflow is a saved list of steps with a schedule. "
            + "When it runs, each step is an ordinary run under the active "
            + "Pro and the approvals ladder. Workflows run only while the "
            + "app runs; one that comes due while the app is closed runs "
            + "on the next opening and says so in its record.");
        root.addView(header, wrapLp(UiTheme.GAP));

        TextView add = actionButton("New workflow", true);
        add.setOnClickListener(v -> editWorkflow("", "", new JSONArray(),
            new JSONObject()));
        root.addView(add, wrapLp(UiTheme.GAP));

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
            Automations.advanceIfAny(this);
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

    private void pulse(String event) {
        Automations.pulse(event);
    }

    // ---- The list -------------------------------------------

    private void rebuildList() {
        listCol.removeAllViews();
        long now = System.currentTimeMillis();
        long offset = Automations.utcOffsetSecs(now);
        JSONObject state;
        try {
            state = new JSONObject(Core.nativeAutomationsStateJson(now, offset));
        } catch (Throwable e) {
            TextView err = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            err.setText("The workflows list could not be read.");
            listCol.addView(err, wrapLp(UiTheme.GAP));
            return;
        }
        if (!state.optBoolean("enabled", true)) {
            TextView off = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            off.setText("Scheduled automations are turned off in settings.");
            listCol.addView(off, wrapLp(UiTheme.GAP));
        }
        JSONArray workflows = state.optJSONArray("workflows");
        if (workflows == null || workflows.length() == 0) {
            TextView empty = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_MUTED, false);
            empty.setText("No workflows yet. Add one above: name it, give "
                + "it steps, and pick when it runs.");
            listCol.addView(empty, wrapLp(UiTheme.GAP));
        } else {
            for (int i = 0; i < workflows.length(); i++) {
                JSONObject wf = workflows.optJSONObject(i);
                if (wf != null) listCol.addView(workflowRow(wf), wrapLp(UiTheme.GAP));
            }
        }
        JSONArray history = state.optJSONArray("history");
        if (history != null && history.length() > 0) {
            TextView head = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, true);
            head.setText("Run history");
            listCol.addView(head, wrapLp(UiTheme.GAP * 2));
            for (int i = 0; i < history.length(); i++) {
                JSONObject run = history.optJSONObject(i);
                if (run != null) listCol.addView(historyRow(run), wrapLp(UiTheme.GAP));
            }
        }
    }

    private LinearLayout workflowRow(final JSONObject wf) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.VERTICAL);
        row.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
        int p = UiTheme.dp(this, UiTheme.PAD_CARD);
        row.setPadding(p, p, p, p);

        final String id = wf.optString("id", "");
        boolean enabled = wf.optBoolean("enabled", true);

        TextView name = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        name.setText(wf.optString("name", ""));
        row.addView(name);

        TextView schedule = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        schedule.setText(wf.optString("schedule_words", ""));
        row.addView(schedule, wrapLp(2));

        JSONArray steps = wf.optJSONArray("steps");
        if (steps != null) {
            for (int i = 0; i < steps.length(); i++) {
                JSONObject s = steps.optJSONObject(i);
                if (s == null) continue;
                TextView stepLine = UiTheme.text(this, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                stepLine.setText((i + 1) + ". " + s.optString("label", ""));
                row.addView(stepLine, wrapLp(2));
            }
        }

        TextView last = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        last.setText("Last run: " + wf.optString("last_outcome", "Not run yet"));
        row.addView(last, wrapLp(2));

        TextView next = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        next.setText(enabled
            ? (wf.optString("next_due_words", "").isEmpty()
                ? "Runs by hand" : "Next due: " + wf.optString("next_due_words", ""))
            : "Paused");
        row.addView(next, wrapLp(2));

        LinearLayout acts = new LinearLayout(this);
        acts.setOrientation(LinearLayout.HORIZONTAL);
        acts.setGravity(Gravity.CENTER_VERTICAL);
        TextView runNow = actionButton("Run now", false);
        runNow.setOnClickListener(v -> runNow(id));
        acts.addView(runNow);
        TextView edit = actionButton("Edit", false);
        LinearLayout.LayoutParams elp = sideLp();
        edit.setLayoutParams(elp);
        edit.setOnClickListener(v -> {
            JSONArray seedSteps = wf.optJSONArray("steps_json");
            JSONObject seedSchedule = wf.optJSONObject("schedule_json");
            editWorkflow(id, wf.optString("name", ""),
                seedSteps == null ? new JSONArray() : seedSteps,
                seedSchedule == null ? new JSONObject() : seedSchedule);
        });
        acts.addView(edit);
        if (enabled) {
            TextView pause = actionButton("Pause", false);
            pause.setLayoutParams(sideLp());
            pause.setOnClickListener(v -> actOnWorkflow(
                Core.nativeAutomationsPause(id, System.currentTimeMillis())));
            acts.addView(pause);
        } else {
            TextView resume = actionButton("Resume", false);
            resume.setLayoutParams(sideLp());
            resume.setOnClickListener(v -> actOnWorkflow(
                Core.nativeAutomationsResume(id, System.currentTimeMillis())));
            acts.addView(resume);
        }
        TextView delete = actionButton("Delete", false);
        delete.setLayoutParams(sideLp());
        delete.setOnClickListener(v -> new AlertDialog.Builder(this)
            .setTitle("Delete this workflow?")
            .setMessage(wf.optString("name", "")
                + " will stop running on its schedule. "
                + "The deletion is recorded in the workflow store.")
            .setPositiveButton("Delete", (d, which) -> actOnWorkflow(
                Core.nativeAutomationsDelete(id, System.currentTimeMillis())))
            .setNegativeButton("Cancel", null)
            .show());
        acts.addView(delete);
        row.addView(acts, wrapLp(UiTheme.GAP));
        return row;
    }

    private LinearLayout.LayoutParams sideLp() {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        return lp;
    }

    private LinearLayout historyRow(final JSONObject run) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.VERTICAL);
        row.setBackground(UiTheme.rounded(this,
            UiTheme.COLOR_SURFACE, UiTheme.RADIUS_CARD));
        int p = UiTheme.dp(this, UiTheme.PAD_CARD);
        row.setPadding(p, p, p, p);

        TextView head = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, true);
        String when = new SimpleDateFormat("MMM d, h:mm a", Locale.US)
            .format(new Date(run.optLong("started_ms", 0)));
        head.setText(run.optString("workflow_name", "") + " - "
            + run.optString("outcome", "") + " - " + when
            + ("scheduled".equals(run.optString("origin", ""))
                ? (run.optBoolean("late", false) ? " (scheduled, late)" : " (scheduled)")
                : " (by hand)"));
        row.addView(head);

        String blocked = run.optString("blocked_reason", "");
        if (!blocked.isEmpty()) {
            TextView reason = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_WARNING, false);
            reason.setText("Blocked: " + blocked);
            row.addView(reason, wrapLp(2));
        }
        JSONArray steps = run.optJSONArray("steps");
        if (steps != null) {
            for (int i = 0; i < steps.length(); i++) {
                JSONObject s = steps.optJSONObject(i);
                if (s == null) continue;
                String outcome = s.optString("outcome", "");
                if (outcome.isEmpty()) outcome = s.optString("state", "");
                TextView line = UiTheme.text(this, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                line.setText((i + 1) + ". " + s.optString("label", "")
                    + ": " + outcome);
                final String threadId = s.optString("thread_id", "");
                if (!threadId.isEmpty()) {
                    line.setOnClickListener(v -> {
                        Intent intent = new Intent(this, MainActivity.class);
                        intent.putExtra(MainActivity.EXTRA_THREAD_ID, threadId);
                        startActivity(intent);
                    });
                }
                row.addView(line, wrapLp(2));
            }
        }
        return row;
    }

    /** Run a workflow now: the store starts the run and
     *  hands back the first step's prompt; the step opens
     *  as an ordinary run. A refusal (including a blocked
     *  start the store recorded) shows in the notice box. */
    private void runNow(String id) {
        try {
            JSONObject r = new JSONObject(Core.nativeAutomationsStartRun(
                id, System.currentTimeMillis()));
            if (!r.optBoolean("ok", false)) {
                showNotice(r.optString("reason", "The workflow could not start."));
                pulse(r.optString("event", ""));
                rebuildList();
                return;
            }
            pulse(r.optString("event", ""));
            String runId = r.optString("run_id", "");
            String prompt = r.optString("prompt", "");
            if (!Automations.launchStep(this, runId, prompt)) {
                showNotice("The run was recorded but its first step "
                    + "could not be opened.");
            }
        } catch (Throwable e) {
            showNotice("The workflow could not start. " + e.getMessage());
        }
    }

    /** Apply a pause, resume, or delete answer: pulse its
     *  event, show any refusal plainly, rebuild. */
    private void actOnWorkflow(String json) {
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

    // ---- The editor -----------------------------------------
    //
    // One dialog chain for create and edit: name, then the
    // steps list (tap a step to remove it, or add a prompt,
    // playbook, or check step), then the schedule, then the
    // save. The steps and schedule travel as the store's own
    // JSON shapes, so what the editor builds is exactly what
    // pa-automations validates and holds.

    private void editWorkflow(final String id, final String name,
                              final JSONArray steps, final JSONObject schedule) {
        final EditText nameBox = new EditText(this);
        nameBox.setHint("Workflow name");
        nameBox.setText(name);
        nameBox.setTextColor(UiTheme.COLOR_TEXT);
        nameBox.setHintTextColor(UiTheme.COLOR_MUTED);
        new AlertDialog.Builder(this)
            .setTitle(id.isEmpty() ? "New workflow" : "Edit workflow")
            .setView(nameBox)
            .setPositiveButton("Next: steps", (d, which) -> {
                String n = nameBox.getText() == null
                    ? "" : nameBox.getText().toString().trim();
                if (n.isEmpty()) {
                    showNotice("The workflow needs a name.");
                    return;
                }
                editSteps(id, n, steps, schedule);
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void editSteps(final String id, final String name,
                           final JSONArray steps, final JSONObject schedule) {
        List<String> items = new ArrayList<>();
        for (int i = 0; i < steps.length(); i++) {
            JSONObject s = steps.optJSONObject(i);
            items.add((i + 1) + ". " + stepLabel(s) + "  (tap to remove)");
        }
        items.add("Add a prompt step");
        items.add("Add a playbook step");
        items.add("Add a check step");
        items.add("Next: schedule");
        new AlertDialog.Builder(this)
            .setTitle("Steps for " + name)
            .setItems(items.toArray(new String[0]), (d, which) -> {
                if (which < steps.length()) {
                    JSONArray kept = new JSONArray();
                    for (int i = 0; i < steps.length(); i++) {
                        if (i != which) kept.put(steps.optJSONObject(i));
                    }
                    editSteps(id, name, kept, schedule);
                } else if (which == steps.length()) {
                    addPromptStep(id, name, steps, schedule);
                } else if (which == steps.length() + 1) {
                    addPlaybookStep(id, name, steps, schedule);
                } else if (which == steps.length() + 2) {
                    addCheckStep(id, name, steps, schedule);
                } else {
                    if (steps.length() == 0) {
                        showNotice("The workflow needs at least one step.");
                        editSteps(id, name, steps, schedule);
                        return;
                    }
                    editSchedule(id, name, steps, schedule);
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private String stepLabel(JSONObject s) {
        if (s == null) return "Step";
        String kind = s.optString("kind", "");
        if ("prompt".equals(kind)) {
            String text = s.optString("text", "");
            return "Prompt: " + (text.length() > 40 ? text.substring(0, 40) + "..." : text);
        }
        if ("playbook".equals(kind)) return "Playbook: " + s.optString("name", "");
        if ("check".equals(kind)) return "Check: " + s.optString("command", "");
        return kind;
    }

    private void addPromptStep(final String id, final String name,
                               final JSONArray steps, final JSONObject schedule) {
        final EditText box = new EditText(this);
        box.setHint("What should the agent do in this step?");
        box.setTextColor(UiTheme.COLOR_TEXT);
        box.setHintTextColor(UiTheme.COLOR_MUTED);
        new AlertDialog.Builder(this)
            .setTitle("Prompt step")
            .setView(box)
            .setPositiveButton("Add step", (d, which) -> {
                String text = box.getText() == null
                    ? "" : box.getText().toString().trim();
                if (text.isEmpty()) {
                    showNotice("A prompt step needs its prompt.");
                    editSteps(id, name, steps, schedule);
                    return;
                }
                try {
                    JSONObject s = new JSONObject();
                    s.put("kind", "prompt");
                    s.put("text", text);
                    steps.put(s);
                } catch (Throwable ignored) { }
                editSteps(id, name, steps, schedule);
            })
            .setNegativeButton("Back", (d, which) -> editSteps(id, name, steps, schedule))
            .show();
    }

    private void addPlaybookStep(final String id, final String name,
                                 final JSONArray steps, final JSONObject schedule) {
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
            editSteps(id, name, steps, schedule);
            return;
        }
        new AlertDialog.Builder(this)
            .setTitle("Pick a playbook")
            .setItems(names.toArray(new String[0]), (d, which) -> {
                try {
                    JSONObject s = new JSONObject();
                    s.put("kind", "playbook");
                    s.put("name", names.get(which));
                    s.put("source", sourceWord(sources.get(which)));
                    steps.put(s);
                } catch (Throwable ignored) { }
                editSteps(id, name, steps, schedule);
            })
            .setNegativeButton("Back", (d, which) -> editSteps(id, name, steps, schedule))
            .show();
    }

    /** Catalog source word to the store's source word. */
    private static String sourceWord(String source) {
        if ("built_in".equals(source)) return "bundled";
        if ("project".equals(source)) return "workspace";
        return "user";
    }

    private void addCheckStep(final String id, final String name,
                              final JSONArray steps, final JSONObject schedule) {
        final EditText box = new EditText(this);
        box.setHint("The command that proves the step worked");
        box.setTextColor(UiTheme.COLOR_TEXT);
        box.setHintTextColor(UiTheme.COLOR_MUTED);
        new AlertDialog.Builder(this)
            .setTitle("Check step")
            .setView(box)
            .setPositiveButton("Next", (d, which) -> {
                String command = box.getText() == null
                    ? "" : box.getText().toString().trim();
                if (command.isEmpty()) {
                    showNotice("A check step needs its command.");
                    editSteps(id, name, steps, schedule);
                    return;
                }
                addCheckAttempts(id, name, steps, schedule, command);
            })
            .setNegativeButton("Back", (d, which) -> editSteps(id, name, steps, schedule))
            .show();
    }

    private void addCheckAttempts(final String id, final String name,
                                  final JSONArray steps, final JSONObject schedule,
                                  final String command) {
        final EditText box = new EditText(this);
        box.setHint("Attempts");
        box.setText("3");
        box.setTextColor(UiTheme.COLOR_TEXT);
        box.setHintTextColor(UiTheme.COLOR_MUTED);
        new AlertDialog.Builder(this)
            .setTitle("How many attempts?")
            .setView(box)
            .setPositiveButton("Add step", (d, which) -> {
                int attempts = 3;
                try {
                    attempts = Integer.parseInt(box.getText().toString().trim());
                } catch (Throwable ignored) { }
                if (attempts < 1) attempts = 1;
                try {
                    JSONObject s = new JSONObject();
                    s.put("kind", "check");
                    s.put("command", command);
                    s.put("max_attempts", attempts);
                    steps.put(s);
                } catch (Throwable ignored) { }
                editSteps(id, name, steps, schedule);
            })
            .setNegativeButton("Back", (d, which) -> editSteps(id, name, steps, schedule))
            .show();
    }

    private void editSchedule(final String id, final String name,
                              final JSONArray steps, final JSONObject schedule) {
        final String[] kinds = {
            "Manual only", "Once", "Every hour", "Daily", "Weekly"};
        new AlertDialog.Builder(this)
            .setTitle("When does it run?")
            .setItems(kinds, (d, which) -> {
                try {
                    if (which == 0) {
                        JSONObject s = new JSONObject();
                        s.put("kind", "manual");
                        saveWorkflow(id, name, steps, s);
                    } else if (which == 1) {
                        pickOnceTime(id, name, steps);
                    } else if (which == 2) {
                        JSONObject s = new JSONObject();
                        s.put("kind", "hourly");
                        saveWorkflow(id, name, steps, s);
                    } else if (which == 3) {
                        pickClockTime(id, name, steps, "daily", null);
                    } else {
                        pickDays(id, name, steps);
                    }
                } catch (Throwable e) {
                    showNotice("That schedule could not be set. " + e.getMessage());
                }
            })
            .setNegativeButton("Back", (d, which) -> editSteps(id, name, steps, schedule))
            .show();
    }

    /** Once: a date and time in words, "2026-12-28 8:00",
     *  read in the device zone. */
    private void pickOnceTime(final String id, final String name,
                              final JSONArray steps) {
        final EditText box = new EditText(this);
        box.setHint("2026-12-28 8:00");
        box.setTextColor(UiTheme.COLOR_TEXT);
        box.setHintTextColor(UiTheme.COLOR_MUTED);
        new AlertDialog.Builder(this)
            .setTitle("Run once at")
            .setView(box)
            .setPositiveButton("Next", (d, which) -> {
                String t = box.getText() == null
                    ? "" : box.getText().toString().trim();
                Long atMs = parseOnce(t);
                if (atMs == null) {
                    showNotice("The time could not be read. Use a date and "
                        + "time like 2026-12-28 8:00.");
                    return;
                }
                try {
                    JSONObject s = new JSONObject();
                    s.put("kind", "once");
                    s.put("at_ms", atMs.longValue());
                    saveWorkflow(id, name, steps, s);
                } catch (Throwable e) {
                    showNotice("That schedule could not be set. " + e.getMessage());
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private Long parseOnce(String t) {
        try {
            SimpleDateFormat f = new SimpleDateFormat("yyyy-MM-dd H:mm", Locale.US);
            f.setTimeZone(TimeZone.getDefault());
            Date parsed = f.parse(t);
            return parsed == null ? null : parsed.getTime();
        } catch (Throwable e) {
            return null;
        }
    }

    private void pickDays(final String id, final String name,
                          final JSONArray steps) {
        final String[] dayLabels = {
            "Monday", "Tuesday", "Wednesday", "Thursday",
            "Friday", "Saturday", "Sunday"};
        final boolean[] checked = new boolean[7];
        new AlertDialog.Builder(this)
            .setTitle("On which days?")
            .setMultiChoiceItems(dayLabels, checked,
                (d, which, isChecked) -> checked[which] = isChecked)
            .setPositiveButton("Next", (d, which) -> {
                JSONArray days = new JSONArray();
                for (int i = 0; i < 7; i++) {
                    if (checked[i]) days.put(i);
                }
                if (days.length() == 0) {
                    showNotice("A weekly workflow needs at least one day.");
                    return;
                }
                pickClockTime(id, name, steps, "weekly", days);
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void pickClockTime(final String id, final String name,
                               final JSONArray steps, final String kind,
                               final JSONArray days) {
        final EditText box = new EditText(this);
        box.setHint("8:00");
        box.setText("8:00");
        box.setTextColor(UiTheme.COLOR_TEXT);
        box.setHintTextColor(UiTheme.COLOR_MUTED);
        new AlertDialog.Builder(this)
            .setTitle("At what time?")
            .setView(box)
            .setPositiveButton("Save workflow", (d, which) -> {
                String t = box.getText() == null
                    ? "" : box.getText().toString().trim();
                long minute = parseClock(t);
                if (minute < 0) {
                    showNotice("The time could not be read. Use an hour "
                        + "like 8:00 or 20:30.");
                    return;
                }
                try {
                    JSONObject s = new JSONObject();
                    s.put("kind", kind);
                    s.put("minute_of_day", minute);
                    if (days != null) s.put("days", days);
                    saveWorkflow(id, name, steps, s);
                } catch (Throwable e) {
                    showNotice("That schedule could not be set. " + e.getMessage());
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

    private void saveWorkflow(String id, String name, JSONArray steps,
                              JSONObject schedule) {
        try {
            JSONObject r = new JSONObject(Core.nativeAutomationsSave(
                id, name, steps.toString(), schedule.toString(),
                System.currentTimeMillis()));
            if (!r.optBoolean("ok", false)) {
                showNotice(r.optString("reason", "The workflow could not be saved."));
                return;
            }
            pulse(r.optString("event", ""));
            showNotice("Workflow saved: " + r.optString("name", name) + ".");
            rebuildList();
        } catch (Throwable e) {
            showNotice("The workflow could not be saved. " + e.getMessage());
        }
    }
}
