package net.itak.phoneagent;

import android.app.Activity;
import android.os.Bundle;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Loop extras (KG19): steering messages between steps,
 * side questions, subagents in the loop, and goals with
 * a judge and auto-continue, all in core/07-agent-loop
 * behind the agent session's command channel.
 *
 * This screen is the working surface for the bundle. It
 * opens its own agent session through the same JNI door
 * a live run uses and drives every extra through
 * nativeAgentCommand, showing each action the core
 * answers with. The model calls a live run would make
 * (the side answer, the delegate's work, the judge's
 * verdict) are stub doors here: the fields carry stub
 * text the user can edit, so the whole bundle can be
 * exercised end to end with no model connected. In a
 * live run, AgentRunner carries the same commands (its
 * loop-extra methods) and the real model calls fill
 * those doors.
 */
public class LoopExtrasActivity extends Activity {

    public static final String TITLE = "Loop extras";

    public static final String INTRO =
        "Steering, side questions, subagents, and goals "
        + "for a running task. Everything here runs "
        + "through the agent loop core; the answer fields "
        + "are stubs standing in for the model calls a "
        + "live run makes.";

    private long handle = 0;
    private TextView out;
    private EditText steerText;
    private EditText sideText;
    private EditText sideAnswer;
    private EditText subName;
    private EditText subPrompt;
    private EditText subResult;
    private EditText goalText;
    private EditText verdictText;
    private int steerCount = 0;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        LinearLayout top = new LinearLayout(this);
        top.setOrientation(LinearLayout.HORIZONTAL);
        TextView back = UiTheme.text(this, UiTheme.TEXT_HEADLINE,
            UiTheme.COLOR_TEXT, false);
        back.setText("<");
        back.setPadding(0, 0, UiTheme.dp(this, UiTheme.GAP), 0);
        back.setOnClickListener(v -> finish());
        top.addView(back);
        TextView title = UiTheme.text(this, UiTheme.TEXT_TITLE,
            UiTheme.COLOR_TEXT, true);
        title.setText(TITLE);
        top.addView(title);
        root.addView(top);

        LinearLayout body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        ScrollView scroll = new ScrollView(this);
        scroll.addView(body);
        root.addView(scroll, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));
        setContentView(root);

        TextView intro = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        intro.setText(INTRO);
        body.addView(intro);

        out = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        out.setText("Opening a session...");
        body.addView(out);

        heading(body, "Steering messages");
        steerText = field(body, "Message sent while the task works");
        button(body, "Queue steering message", v -> {
            steerCount++;
            show(command(steerCommand()));
        });
        button(body, "Take steering for the next turn",
            v -> show(command(simple("steer_take"))));

        heading(body, "Side question (/btw)");
        sideText = field(body, "Quick side question");
        sideAnswer = field(body, "Stub side answer");
        sideAnswer.setText("Stub answer from the side call.");
        button(body, "Ask side question", v -> {
            JSONObject ans = command(textCommand("side_question",
                sideText.getText().toString()));
            show(ans);
            if (ans != null) {
                JSONObject rec = new JSONObject();
                try {
                    rec.put("command", "side_answer");
                    rec.put("text", sideText.getText().toString());
                    rec.put("note", sideAnswer.getText().toString());
                } catch (Throwable ignored) {
                }
                show(command(rec));
            }
        });

        heading(body, "Subagents in the loop");
        subName = field(body, "Subagent name");
        subName.setText("Scout");
        subPrompt = field(body, "Delegated task");
        subPrompt.setText("Find where the settings live.");
        subResult = field(body, "Stub subagent result");
        subResult.setText("They live in the settings store.");
        button(body, "Spawn subagent", v -> {
            JSONObject c = new JSONObject();
            try {
                c.put("command", "subagent_spawn");
                c.put("id", "stub-task-1");
                c.put("note", subName.getText().toString());
                c.put("text", subPrompt.getText().toString());
                c.put("background", true);
            } catch (Throwable ignored) {
            }
            show(command(c));
        });
        button(body, "Report stub result", v -> {
            JSONObject c = new JSONObject();
            try {
                c.put("command", "subagent_report");
                c.put("id", "stub-task-1");
                c.put("allow", true);
                c.put("text", subResult.getText().toString());
            } catch (Throwable ignored) {
            }
            show(command(c));
        });
        button(body, "Subagent status",
            v -> show(command(simple("subagent_status"))));
        button(body, "Stop subagent", v -> {
            JSONObject c = new JSONObject();
            try {
                c.put("command", "subagent_stop");
                c.put("id", "stub-task-1");
            } catch (Throwable ignored) {
            }
            show(command(c));
        });

        heading(body, "Goal with a judge");
        goalText = field(body, "Goal");
        goalText.setText("Prove the loop extras work.");
        verdictText = field(body, "Stub judge verdict (JSON)");
        verdictText.setText("{\"verdict\":\"continue\",\"reason\":"
            + "\"More proof is needed.\",\"next\":\"Run the "
            + "remaining checks.\",\"changed\":\"Exercised "
            + "the extras.\",\"parts\":[{\"name\":\"Extras "
            + "surface\",\"done\":true},{\"name\":\"Judge "
            + "flow\",\"done\":false}]}");
        button(body, "Set goal", v -> show(command(
            textCommand("goal_set", goalText.getText().toString()))));
        button(body, "Goal status",
            v -> show(command(simple("goal_status"))));
        button(body, "Build judge check", v -> show(command(
            simple("goal_check_request"))));
        button(body, "Send stub verdict", v -> show(command(
            textCommand("goal_check",
                verdictText.getText().toString()))));
        button(body, "Send met verdict", v -> show(command(
            textCommand("goal_check",
                "{\"verdict\":\"met\",\"reason\":\"The "
                + "conversation proves it.\",\"changed\":"
                + "\"Finished the checks.\"}"))));
        button(body, "Clear goal",
            v -> show(command(simple("goal_clear"))));

        openSession();
    }

    @Override
    protected void onDestroy() {
        if (handle != 0) {
            try {
                Core.nativeAgentEnd(handle);
            } catch (Throwable ignored) {
            }
            handle = 0;
        }
        super.onDestroy();
    }

    private void openSession() {
        try {
            JSONObject begin = new JSONObject();
            begin.put("mode", "act");
            begin.put("brain_class", "local");
            begin.put("window_tokens", 8192);
            JSONArray messages = new JSONArray();
            JSONObject first = new JSONObject();
            first.put("role", "user");
            first.put("content", "Exercise the loop extras.");
            messages.put(first);
            begin.put("messages", messages);
            String outJson = Core.nativeAgentBegin(begin.toString());
            JSONObject parsed = new JSONObject(outJson);
            handle = parsed.optLong("handle", 0);
            show(parsed.optJSONObject("action"));
        } catch (Throwable t) {
            Core.nativeDiag("loop extras: session open failed: "
                + t.getClass().getSimpleName());
            out.setText("The agent session could not open.");
        }
    }

    private JSONObject steerCommand() {
        JSONObject c = new JSONObject();
        try {
            c.put("command", "steer");
            c.put("prompt_id", "stub-" + steerCount);
            c.put("text", steerText.getText().toString());
        } catch (Throwable ignored) {
        }
        return c;
    }

    private JSONObject simple(String name) {
        JSONObject c = new JSONObject();
        try {
            c.put("command", name);
        } catch (Throwable ignored) {
        }
        return c;
    }

    private JSONObject textCommand(String name, String text) {
        JSONObject c = simple(name);
        try {
            c.put("text", text == null ? "" : text);
        } catch (Throwable ignored) {
        }
        return c;
    }

    private JSONObject command(JSONObject c) {
        if (handle == 0 || c == null) return null;
        try {
            String raw = Core.nativeAgentCommand(handle, c.toString());
            if (raw == null || raw.isEmpty()) return null;
            return new JSONObject(raw);
        } catch (Throwable t) {
            Core.nativeDiag("loop extras: command failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    /** Shows one action answer: its action word, then the
     *  most useful fields, trimmed for the screen. */
    private void show(JSONObject ans) {
        if (ans == null) {
            out.setText("No answer from the loop core.");
            return;
        }
        StringBuilder sb = new StringBuilder();
        sb.append("Action: ").append(ans.optString("action", "?"));
        String[] keys = {"queued", "mode", "thread_turns",
            "active", "report", "text", "kickoff", "message",
            "judge_prompt", "status", "turn", "turn_limit",
            "reason"};
        for (String key : keys) {
            if (!ans.has(key)) continue;
            String value = ans.optString(key, "");
            if (value.isEmpty()) {
                value = String.valueOf(ans.opt(key));
            }
            if (value.length() > 600) {
                value = value.substring(0, 600) + "...";
            }
            sb.append("\n").append(key).append(": ").append(value);
        }
        JSONArray trail = ans.optJSONArray("trail");
        if (trail != null && trail.length() > 0) {
            sb.append("\nTrail:");
            for (int i = 0; i < trail.length(); i++) {
                sb.append("\n- ").append(trail.optString(i, ""));
            }
        }
        out.setText(sb.toString());
    }

    private void heading(LinearLayout body, String text) {
        TextView h = UiTheme.text(this, UiTheme.TEXT_HEADLINE,
            UiTheme.COLOR_TEXT, true);
        h.setText(text);
        LinearLayout.LayoutParams lp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        body.addView(h, lp);
    }

    private EditText field(LinearLayout body, String hint) {
        EditText e = new EditText(this);
        e.setHint(hint);
        e.setTextColor(UiTheme.COLOR_TEXT);
        body.addView(e);
        return e;
    }

    private void button(LinearLayout body, String label,
                        android.view.View.OnClickListener onClick) {
        Button b = new Button(this);
        b.setText(label);
        b.setOnClickListener(onClick);
        body.addView(b);
    }
}
