package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Context;
import android.content.SharedPreferences;
import android.os.Bundle;
import android.view.View;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;

/**
 * The GitHub workspace screen (NG28): import a GitHub
 * repository into its own workspace, connect the current
 * workspace to a repository, and publish picked files
 * through commit, push, and a pull request.
 *
 * Every action runs in Rust through
 * Core.nativeGithubWorkspace; this screen only collects
 * the inputs, shows the state, and runs the approval
 * step. Publishing is a two-stage flow, like the GitHub
 * write tools: the Publish button first prepares the
 * change and shows its summary in an approval dialog, and
 * only an Allow there notes the approval grant the
 * publish then consumes. Opening a pull request is the
 * second stage and takes its own separate approval.
 * Publishing also stays behind the
 * github_workspace_publish_enabled setting, which ships
 * off; the native side refuses plainly while it is off.
 *
 * The GitHub token is read from KeyVault at call time and
 * handed to the native side for the API calls. It is
 * never logged, never put in a diagnostic line, and never
 * shown.
 */
public class GithubWorkspaceActivity extends Activity {

    public static final String PREFS_FILE = "github_workspace";
    public static final String PREF_CURRENT_DIR = "current_dir";

    public static final String INTRO_TEXT =
        "Import a GitHub repository into its own workspace, "
            + "or connect this workspace to one. Publishing "
            + "commits the files you pick, pushes the branch, "
            + "and, with a second approval, opens a pull "
            + "request. Nothing is published without your "
            + "approval for that exact change.";

    private LinearLayout content;
    private EditText importField;
    private EditText connectField;
    private EditText messageField;
    private EditText baseField;
    private EditText titleField;
    private EditText bodyField;
    private CheckBox draftBox;
    private TextView statusView;
    private final Map<String, CheckBox> changeBoxes =
        new LinkedHashMap<>();
    private JSONObject lastState;
    private JSONObject lastPlan;

    // ---- Saved state ----------------------------------------------

    static SharedPreferences prefs(Context ctx) {
        return ctx.getSharedPreferences(PREFS_FILE,
            Context.MODE_PRIVATE);
    }

    /** The folder the workspace actions act on: the last
     *  imported repository, or the main workspace folder
     *  when nothing has been imported yet. */
    String currentDir() {
        String saved = prefs(this).getString(PREF_CURRENT_DIR, "");
        if (saved != null && !saved.isEmpty()) return saved;
        return new File(getFilesDir(), "workspace")
            .getAbsolutePath();
    }

    void setCurrentDir(String dir) {
        prefs(this).edit().putString(PREF_CURRENT_DIR, dir)
            .apply();
    }

    private String token() {
        String t = KeyVault.get(this, GithubActivity.TOKEN_RECORD);
        return t == null ? "" : t;
    }

    // ---- Screen ---------------------------------------------------

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        GithubActivity.diag("github workspace opened");

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this, "GitHub workspace",
            UiTheme.COLOR_TEXT));

        content = new LinearLayout(this);
        content.setOrientation(LinearLayout.VERTICAL);
        root.addView(content);
        build();

        setContentView(scroll);
    }

    private void build() {
        content.removeAllViews();
        changeBoxes.clear();

        content.addView(bodyText(INTRO_TEXT));

        sectionTitle("Import a repository");
        importField = field("owner/repository or GitHub URL");
        content.addView(importField);
        content.addView(button("Import repository", v ->
            doImport(importField.getText().toString())));
        content.addView(button("List my repositories", v ->
            doListRepos()));

        sectionTitle("Current workspace");
        content.addView(bodyText(currentDir()));
        content.addView(button("Use the main workspace", v -> {
            setCurrentDir(new File(getFilesDir(), "workspace")
                .getAbsolutePath());
            build();
        }));

        sectionTitle("Connect to a repository");
        connectField = field("owner/repository or GitHub URL");
        content.addView(connectField);
        content.addView(button("Connect", v ->
            doConnect(connectField.getText().toString())));

        sectionTitle("Repository and publishing");
        content.addView(button("Refresh repository state", v ->
            doInspect()));
        messageField = field("Commit message");
        content.addView(messageField);
        content.addView(button("Publish picked files", v ->
            doPreparePublish(true)));
        content.addView(button("Push existing commits only", v ->
            doPreparePublish(false)));

        sectionTitle("Pull request");
        baseField = field("Base branch (blank for the default)");
        content.addView(baseField);
        titleField = field("Pull request title");
        content.addView(titleField);
        bodyField = field("Pull request body");
        content.addView(bodyField);
        draftBox = new CheckBox(this);
        draftBox.setText("Open as a draft");
        draftBox.setTextColor(UiTheme.COLOR_TEXT);
        draftBox.setChecked(true);
        content.addView(draftBox);
        content.addView(button("Review pull request", v ->
            doPreparePr()));
        content.addView(button("Open pull request", v ->
            doOpenPrApproval()));

        statusView = bodyText("");
        content.addView(statusView);
    }

    // ---- Actions --------------------------------------------------

    private interface Result {
        void onResult(JSONObject out);
    }

    /** Runs one native workspace action off the UI thread
     *  and hands the parsed reply back on it. */
    private void runNative(JSONObject action, Result result) {
        final String text = action.toString();
        final String tok = token();
        new Thread(() -> {
            JSONObject out;
            try {
                String reply = Core.nativeGithubWorkspace(text, tok);
                out = new JSONObject(reply == null ? "" : reply);
            } catch (Throwable t) {
                GithubActivity.diag("github workspace: native call "
                    + "failed: " + t.getClass().getSimpleName());
                out = new JSONObject();
                try {
                    out.put("ok", false);
                    out.put("error", "The workspace action could "
                        + "not run on this phone.");
                } catch (Throwable ignored) {}
            }
            final JSONObject done = out;
            runOnUiThread(() -> result.onResult(done));
        }, "github-workspace").start();
    }

    private void showError(JSONObject out) {
        String error = out.optString("error", "The action failed.");
        statusView.setText(error);
        GithubActivity.diag("github workspace: action failed");
    }

    private void doListRepos() {
        JSONObject action = new JSONObject();
        try {
            action.put("action", "list_repos");
            action.put("page", 1);
        } catch (Throwable ignored) {}
        runNative(action, out -> {
            if (!out.optBoolean("ok", false)) {
                showError(out);
                return;
            }
            JSONArray repos = out.optJSONArray("repos");
            if (repos == null || repos.length() == 0) {
                statusView.setText("No repositories were returned.");
                return;
            }
            statusView.setText("Your repositories, most recently "
                + "updated first. Tap one above after copying it "
                + "into the import field, or type it there.");
            StringBuilder sb = new StringBuilder();
            for (int i = 0; i < repos.length(); i++) {
                if (i > 0) sb.append("\n");
                sb.append(repos.optString(i, ""));
            }
            importField.setText("");
            statusView.setText(sb.toString());
        });
    }

    private void doImport(String input) {
        JSONObject action = new JSONObject();
        try {
            action.put("action", "import");
            action.put("input", input == null ? "" : input.trim());
        } catch (Throwable ignored) {}
        runNative(action, out -> {
            if (!out.optBoolean("ok", false)) {
                showError(out);
                GithubActivity.pulse("github_workspace_import_failed");
                return;
            }
            String dir = out.optString("dir", "");
            if (!dir.isEmpty()) setCurrentDir(dir);
            GithubActivity.pulse("github_workspace_imported");
            GithubActivity.diag("github workspace: import ok");
            build();
            statusView.setText(out.optString("message",
                "Imported."));
            doInspect();
        });
    }

    private void doConnect(String input) {
        JSONObject action = new JSONObject();
        try {
            action.put("action", "connect");
            action.put("dir", currentDir());
            action.put("input", input == null ? "" : input.trim());
        } catch (Throwable ignored) {}
        runNative(action, out -> {
            if (!out.optBoolean("ok", false)) {
                showError(out);
                return;
            }
            statusView.setText(out.optString("message",
                "Connected."));
            GithubActivity.pulse("github_workspace_connected");
            GithubActivity.diag("github workspace: connect ok");
            doInspect();
        });
    }

    private void doInspect() {
        JSONObject action = new JSONObject();
        try {
            action.put("action", "inspect");
            action.put("dir", currentDir());
        } catch (Throwable ignored) {}
        runNative(action, out -> {
            if (!out.optBoolean("ok", false)) {
                lastState = null;
                showError(out);
                return;
            }
            lastState = out.optJSONObject("state");
            renderState();
        });
    }

    /** Shows the inspected state and rebuilds the change
     *  picker from it. The picker rows are inserted right
     *  after the status view's section by rebuilding the
     *  whole screen around the state. */
    private void renderState() {
        if (lastState == null) return;
        build();
        String remote = lastState.optString("remote_url", "");
        String branch = lastState.optString("branch", "");
        String head = lastState.optString("head", "");
        StringBuilder sb = new StringBuilder();
        sb.append("Repository: ").append(remote).append("\n");
        sb.append("Branch: ").append(branch).append("\n");
        sb.append("Head: ").append(head.isEmpty() ? "no commits yet"
            : head.substring(0, Math.min(12, head.length())));
        statusView.setText(sb.toString());
        JSONArray changes = lastState.optJSONArray("changes");
        if (changes == null || changes.length() == 0) {
            statusView.append("\nNo changes. The workspace is clean.");
            return;
        }
        statusView.append("\nPick the files to publish:");
        for (int i = 0; i < changes.length(); i++) {
            JSONObject change = changes.optJSONObject(i);
            if (change == null) continue;
            String path = change.optString("path", "");
            String status = change.optString("status", "");
            CheckBox box = new CheckBox(this);
            box.setText(status + "  " + path);
            box.setTextColor(UiTheme.COLOR_TEXT);
            box.setChecked(true);
            changeBoxes.put(path, box);
            content.addView(box);
        }
    }

    private void doPreparePublish(final boolean commit) {
        final List<String> picked = new ArrayList<>();
        if (commit) {
            for (Map.Entry<String, CheckBox> e
                    : changeBoxes.entrySet()) {
                if (e.getValue().isChecked()) picked.add(e.getKey());
            }
        }
        final String message = commit
            ? messageField.getText().toString() : "";
        JSONObject action = new JSONObject();
        try {
            action.put("action", "prepare_publish");
            action.put("dir", currentDir());
            action.put("paths", new JSONArray(picked));
            action.put("message", message);
            action.put("commit", commit);
        } catch (Throwable ignored) {}
        runNative(action, out -> {
            if (!out.optBoolean("ok", false)) {
                showError(out);
                return;
            }
            String summary = out.optString("summary", "");
            new AlertDialog.Builder(GithubWorkspaceActivity.this)
                .setTitle("Approve this publish")
                .setMessage(summary)
                .setNegativeButton("Cancel", null)
                .setPositiveButton("Allow", (dialog, which) ->
                    doNoteAndPublish(picked, message, commit))
                .show();
        });
    }

    private void doNoteAndPublish(final List<String> picked,
            final String message, final boolean commit) {
        JSONObject note = new JSONObject();
        try {
            note.put("action", "note_approval");
            note.put("kind", "publish");
            note.put("dir", currentDir());
            note.put("paths", new JSONArray(picked));
            note.put("message", message);
            note.put("commit", commit);
            note.put("rung", 0);
        } catch (Throwable ignored) {}
        runNative(note, noted -> {
            if (!noted.optBoolean("ok", false)) {
                showError(noted);
                return;
            }
            JSONObject action = new JSONObject();
            try {
                action.put("action", "publish");
                action.put("dir", currentDir());
                action.put("paths", new JSONArray(picked));
                action.put("message", message);
                action.put("commit", commit);
            } catch (Throwable ignored) {}
            runNative(action, out -> {
                if (!out.optBoolean("ok", false)) {
                    showError(out);
                    GithubActivity.pulse(
                        "github_workspace_publish_failed");
                    return;
                }
                statusView.setText(out.optString("message",
                    "Published."));
                GithubActivity.pulse("github_workspace_published");
                GithubActivity.diag("github workspace: publish ok");
                doInspect();
            });
        });
    }

    private void doPreparePr() {
        JSONObject action = new JSONObject();
        try {
            action.put("action", "prepare_pr");
            action.put("dir", currentDir());
            String base = baseField.getText().toString().trim();
            if (!base.isEmpty()) action.put("base", base);
        } catch (Throwable ignored) {}
        runNative(action, out -> {
            if (!out.optBoolean("ok", false)) {
                showError(out);
                return;
            }
            lastPlan = out.optJSONObject("plan");
            String suggested = out.optString("suggested_title", "");
            if (!suggested.isEmpty()
                    && titleField.getText().toString().isEmpty()) {
                titleField.setText(suggested);
            }
            if (lastPlan == null) return;
            JSONObject branch = lastPlan.optJSONObject("branch");
            JSONObject existing = lastPlan.optJSONObject("existing");
            StringBuilder sb = new StringBuilder();
            if (branch != null) {
                sb.append("Branch ").append(branch.optString("branch"))
                    .append(" against ")
                    .append(branch.optString("base"))
                    .append(": ").append(branch.optInt("ahead"))
                    .append(" commit(s) ahead, ")
                    .append(branch.optInt("behind"))
                    .append(" behind, ")
                    .append(branch.optBoolean("pushed", false)
                        ? "pushed" : "not fully pushed")
                    .append(".");
            }
            if (existing != null) {
                sb.append("\nAn open pull request already exists: #")
                    .append(existing.optInt("number")).append(" ")
                    .append(existing.optString("url"));
            }
            statusView.setText(sb.toString());
        });
    }

    private void doOpenPrApproval() {
        final String base = baseField.getText().toString().trim();
        final String title = titleField.getText().toString();
        final String body = bodyField.getText().toString();
        final boolean draft = draftBox.isChecked();
        String message = "Open a pull request titled \"" + title
            + "\"" + (base.isEmpty() ? " against the default branch"
                : " against " + base)
            + (draft ? ", as a draft" : "") + "?";
        new AlertDialog.Builder(this)
            .setTitle("Approve this pull request")
            .setMessage(message)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Allow", (dialog, which) ->
                doNoteAndOpenPr(base, title, body, draft))
            .show();
    }

    private void doNoteAndOpenPr(final String base,
            final String title, final String body,
            final boolean draft) {
        // The grant binds to the plan's resolved base, so
        // resolve it the same way the native open does:
        // through a prepare call first when no base was
        // typed.
        if (base.isEmpty()) {
            JSONObject prep = new JSONObject();
            try {
                prep.put("action", "prepare_pr");
                prep.put("dir", currentDir());
            } catch (Throwable ignored) {}
            runNative(prep, out -> {
                if (!out.optBoolean("ok", false)) {
                    showError(out);
                    return;
                }
                JSONObject plan = out.optJSONObject("plan");
                JSONObject branch = plan == null ? null
                    : plan.optJSONObject("branch");
                String resolved = branch == null ? ""
                    : branch.optString("base", "");
                doNoteAndOpenPr(resolved, title, body, draft);
            });
            return;
        }
        JSONObject note = new JSONObject();
        try {
            note.put("action", "note_approval");
            note.put("kind", "open_pr");
            note.put("dir", currentDir());
            note.put("base", base);
            note.put("title", title);
            note.put("body", body);
            note.put("draft", draft);
            note.put("rung", 0);
        } catch (Throwable ignored) {}
        runNative(note, noted -> {
            if (!noted.optBoolean("ok", false)) {
                showError(noted);
                return;
            }
            JSONObject action = new JSONObject();
            try {
                action.put("action", "open_pr");
                action.put("dir", currentDir());
                action.put("base", base);
                action.put("title", title);
                action.put("body", body);
                action.put("draft", draft);
            } catch (Throwable ignored) {}
            runNative(action, out -> {
                if (!out.optBoolean("ok", false)) {
                    showError(out);
                    GithubActivity.pulse(
                        "github_workspace_pr_failed");
                    return;
                }
                JSONObject pr = out.optJSONObject("pr");
                if (pr != null) {
                    statusView.setText("Pull request #"
                        + pr.optInt("number") + " opened: "
                        + pr.optString("url"));
                } else {
                    statusView.setText("Pull request opened.");
                }
                GithubActivity.pulse("github_workspace_pr_opened");
                GithubActivity.diag("github workspace: pr ok");
            });
        });
    }

    // ---- Small view helpers ---------------------------------------

    private void sectionTitle(String text) {
        TextView v = UiTheme.text(this, UiTheme.TEXT_SHEET_TITLE,
            UiTheme.COLOR_TEXT, true);
        v.setText(text);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP + 10);
        v.setLayoutParams(lp);
        content.addView(v);
    }

    private EditText field(String hint) {
        EditText e = new EditText(this);
        e.setHint(hint);
        e.setTextColor(UiTheme.COLOR_TEXT);
        e.setHintTextColor(UiTheme.COLOR_MUTED);
        e.setSingleLine(true);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        e.setLayoutParams(lp);
        return e;
    }

    private TextView button(String label,
            View.OnClickListener onClick) {
        TextView b = UiTheme.secondaryButton(this, label);
        b.setContentDescription(label);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        b.setLayoutParams(lp);
        b.setOnClickListener(onClick);
        return b;
    }

    private TextView bodyText(String text) {
        TextView v = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        v.setText(text);
        v.setLineSpacing(0, 1.4f);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP + 6);
        v.setLayoutParams(lp);
        return v;
    }
}
