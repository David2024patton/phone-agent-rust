package net.itak.phoneagent;

import android.os.Bundle;
import android.widget.TextView;

/**
 * Environment: the env_status and doctor screen.
 *
 * Shows the live environment state the agent's
 * env_status tool reports (workspace, code index,
 * plugins, headline tools, GitHub token state) and,
 * under it, the doctor tool's GitHub check list. Both
 * reports come from the Rust core (pa-tools-envdiag);
 * this screen only displays them. The doctor surface
 * here has no token, so its token check reports the
 * plain no-token line; in an agent run the doctor runs
 * with the run's token.
 */
public class EnvDiagActivity extends ForgeBaseActivity {

    private TextView statusView;
    private TextView doctorView;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        buildChrome("Environment");
        content.addView(bodyText(
            "What the agent sees when it asks about this "
                + "device: the workspace and its code "
                + "index, installed plugins, headline "
                + "tools, and GitHub state. The doctor "
                + "checks what actually works."));
        statusView = statusText();
        content.addView(statusView);
        TextView refresh = primaryBtn("Refresh status");
        refresh.setOnClickListener(v -> refresh());
        content.addView(refresh);
        doctorView = statusText();
        content.addView(doctorView);
        TextView runDoctor = primaryBtn("Run doctor");
        runDoctor.setOnClickListener(v -> runDoctor());
        content.addView(runDoctor);
        refresh();
    }

    private void refresh() {
        try {
            String text = Core.nativeEnvDiagStatus();
            statusView.setText(text == null || text.isEmpty()
                ? "No environment report yet." : text);
        } catch (Throwable t) {
            statusView.setText("The environment report "
                + "could not be read.");
            Core.nativeDiag("envdiag screen: status read failed: "
                + t.getClass().getSimpleName());
        }
    }

    private void runDoctor() {
        doctorView.setText("Running the doctor checks...");
        new Thread(() -> {
            String text;
            try {
                text = Core.nativeEnvDiagDoctor();
            } catch (Throwable t) {
                text = "The doctor could not run.";
                Core.nativeDiag("envdiag screen: doctor failed: "
                    + t.getClass().getSimpleName());
            }
            final String shown = text == null || text.isEmpty()
                ? "The doctor reported nothing." : text;
            runOnUiThread(() -> doctorView.setText(shown));
        }).start();
    }
}
