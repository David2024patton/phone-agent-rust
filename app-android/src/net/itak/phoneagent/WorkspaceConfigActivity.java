package net.itak.phoneagent;

import android.app.Activity;
import android.os.Bundle;
import android.view.View;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.File;

/**
 * Workspace config (NG33): the per-workspace
 * harness.json / harness.jsonc document, layered over
 * the app settings. This screen renders the report the
 * Rust core builds (pa-workspace-config): the trust
 * state, the document fingerprint, and one row per key
 * the document names, with the value each layer holds.
 * Every value in the report was redacted in Rust before
 * it crossed the seam, so a secret-shaped value never
 * renders raw here. A document that was never approved,
 * or whose fingerprint changed since approval, shows
 * the trust prompt and changes nothing until the user
 * taps Approve.
 */
public class WorkspaceConfigActivity extends Activity {

    private LinearLayout body;
    private String workspaceDir;
    private String filesDir;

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
        title.setText("Workspace config");
        top.addView(title);
        root.addView(top);

        ScrollView scroll = new ScrollView(this);
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f);
        slp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        scroll.setLayoutParams(slp);
        body = new LinearLayout(this);
        body.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(body);
        root.addView(scroll);
        setContentView(root);

        filesDir = getFilesDir().getAbsolutePath();
        render(false);
    }

    @Override
    protected void onResume() {
        super.onResume();
        if (body != null) {
            render(false);
        }
    }

    private void render(boolean approve) {
        try {
            JSONObject cfg = new JSONObject(
                Core.nativeWorkspaceConfigJson(workspaceDir(), filesDir));
            if (approve) {
                cfg = new JSONObject(Core.nativeWorkspaceConfigApprove(
                    workspaceDir(), filesDir));
                Core.nativePulse("workspace_config_trust_approved");
            }
            body.removeAllViews();
            String state = cfg.optString("state", "absent");
            String dirName = cfg.optString("dirName", "workspace");
            addLine("Workspace folder: " + dirName, false);
            if ("disabled".equals(state)) {
                addLine("Workspace config documents are off in"
                    + " the app settings.", false);
                return;
            }
            if ("absent".equals(state)) {
                addLine("No harness.json or harness.jsonc in this"
                    + " workspace. The app settings apply on their"
                    + " own.", false);
                return;
            }
            addLine("Document: " + cfg.optString("fileName", ""),
                false);
            addLine("Fingerprint: "
                + cfg.optString("fingerprintShort", ""), false);
            if ("refused".equals(state)) {
                addLine("This document could not be read: "
                    + cfg.optString("refusal", ""), true);
                addLine("The app settings apply on their own until"
                    + " the document is fixed.", false);
                return;
            }
            if ("untrusted".equals(state) || "changed".equals(state)) {
                if ("changed".equals(state)) {
                    addLine("This document changed since you"
                        + " approved it (approved fingerprint: "
                        + cfg.optString("approvedFingerprintShort", "")
                        + ").", true);
                } else {
                    addLine("This document has not been approved"
                        + " yet.", true);
                }
                addLine("It takes no effect until you approve this"
                    + " fingerprint.", false);
                Core.nativePulse("workspace_config_trust_prompt");
                Button approveButton = new Button(this);
                approveButton.setText("Approve this document");
                approveButton.setOnClickListener(v -> render(true));
                body.addView(approveButton);
            } else {
                addLine("Trusted: this document is in effect.",
                    false);
                Core.nativePulse("workspace_config_applied");
            }
            addLine("Effective max tokens: app "
                + cfg.optInt("appMaxTokens", 0) + ", effective "
                + cfg.optInt("effectiveMaxTokens", 0) + ".", false);
            if (cfg.optBoolean("gatingActive", false)) {
                addLine("Tool gate: this document gates tools for"
                    + " runs in this workspace. Can edit: "
                    + (cfg.optBoolean("gatingCanEdit", true)
                        ? "yes" : "no")
                    + ". Families allowed: "
                    + cfg.optInt("gatingAllowedFamilies", 0) + ".",
                    false);
                Core.nativePulse("workspace_gating_applied");
            }
            JSONArray warnings = cfg.optJSONArray("warnings");
            if (warnings != null) {
                for (int i = 0; i < warnings.length(); i++) {
                    addLine(warnings.optString(i, ""), true);
                }
            }
            JSONArray rows = cfg.optJSONArray("rows");
            if (rows != null) {
                for (int i = 0; i < rows.length(); i++) {
                    JSONObject row = rows.optJSONObject(i);
                    if (row == null) {
                        continue;
                    }
                    addLine(row.optString("key", ""), true);
                    String appValue = row.optString("appValue", "");
                    if (!appValue.isEmpty()) {
                        addLine("  " + cfg.optString("appLayerLabel",
                            "App settings") + ": " + appValue, false);
                    }
                    addLine("  " + cfg.optString("workspaceLayerLabel",
                        "Workspace document") + ": "
                        + row.optString("workspaceValue", ""), false);
                    addLine("  In effect from: "
                        + row.optString("effectiveSource", ""), false);
                }
            }
            int secrets = cfg.optInt("sensitiveCount", 0);
            if (secrets > 0) {
                addLine(secrets + " secret value(s) in this document"
                    + " are redacted everywhere they would show.",
                    false);
            }
        } catch (Exception e) {
            Core.nativeDiag("workspace config render failed: "
                + e.getClass().getSimpleName());
            body.removeAllViews();
            addLine("Workspace config could not be read.", true);
        }
    }

    private String workspaceDir() {
        if (workspaceDir == null) {
            try {
                JSONObject cfg = new JSONObject(
                    Core.nativeWorkspaceConfigJson(
                        new File(getFilesDir(), "workspace")
                            .getAbsolutePath(),
                        filesDir));
                String dirName = cfg.optString("dirName", "workspace");
                workspaceDir = new File(getFilesDir(), dirName)
                    .getAbsolutePath();
            } catch (Exception e) {
                workspaceDir = new File(getFilesDir(), "workspace")
                    .getAbsolutePath();
            }
        }
        return workspaceDir;
    }

    private void addLine(String text, boolean bold) {
        TextView view = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, bold);
        view.setText(text);
        view.setPadding(0, UiTheme.dp(this, 4), 0, UiTheme.dp(this, 4));
        body.addView(view);
    }
}
