package net.itak.phoneagent;

import android.os.Bundle;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Terminal & environment (0.36.140, environment
 * series part A): the Settings door into the Linux
 * environment.
 *
 * Shows the environment's live state from
 * core/38-linux-env (state word, package count, the
 * prefix's true size on disk, the broken list) and
 * the four actions that run the one install routine:
 * install the core set, install the full set, update
 * and repair, and remove the environment. While an
 * install runs, the progress line polls the native
 * progress snapshot. Nothing on this screen invents
 * state: every word on it comes from a status read.
 */
public class LinuxEnvActivity extends ForgeBaseActivity {

    private TextView statusView;
    private TextView progressView;
    private TextView deployView;
    private PercentBar progressBar;
    private volatile boolean installing;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        buildChrome("Terminal & environment");
        content.addView(bodyText(
            "A real Linux userspace on this phone, "
                + "provisioned from the Termux package "
                + "repository: bash, git, python, node "
                + "and their tools for the shell tools "
                + "to run. The core set is the smallest "
                + "usable set; the full set adds gh, "
                + "python, pip, node and npm."));
        statusView = statusText();
        content.addView(statusView);
        progressView = statusText();
        content.addView(progressView);
        // The percent rides on a bar under the progress
        // line (0.36.146): determinate with its true byte
        // percent while packages download, numberless in
        // the phases that carry no byte count.
        progressBar = new PercentBar(this);
        progressBar.setProgressTintList(
            android.content.res.ColorStateList.valueOf(
                UiTheme.COLOR_ACCENT));
        progressBar.setVisibility(android.view.View.GONE);
        content.addView(progressBar);
        TextView installCore = primaryBtn("Install core set");
        installCore.setOnClickListener(v -> install("core"));
        content.addView(installCore);
        TextView installFull = primaryBtn("Install full set");
        installFull.setOnClickListener(v -> install("full"));
        content.addView(installFull);
        TextView update = secondaryBtn("Update & repair");
        update.setOnClickListener(v -> update());
        content.addView(update);
        TextView remove = secondaryBtn("Remove environment");
        remove.setOnClickListener(v -> uninstall());
        content.addView(remove);
        // The shell-tier copy (0.36.143): the deployed
        // copy of this environment under /data/local/tmp
        // that the privileged shell runs from. The app
        // start drives it; this row shows the last
        // drive's word and the button drives it now.
        deployView = statusText();
        content.addView(deployView);
        TextView deploy = secondaryBtn("Deploy shell-tier copy");
        deploy.setOnClickListener(v -> driveDeploy());
        content.addView(deploy);
        refresh();
    }

    private void driveDeploy() {
        deployView.setText("Deploying the shell-tier copy...");
        ShellTierDeploy.ensureAsync(this, (state, detail) ->
            runOnUiThread(() -> deployView.setText(detail)));
    }

    @Override
    protected void onResume() {
        super.onResume();
        refresh();
    }

    private void refresh() {
        if (installing) return;
        JSONObject o = LinuxEnv.status();
        if (o == null) {
            statusView.setText("The environment state "
                + "could not be read.");
            return;
        }
        if (!o.optBoolean("enabled", false)) {
            statusView.setText("The Linux environment is "
                + "turned off in settings.");
            return;
        }
        String state = o.optString("state", "");
        StringBuilder b = new StringBuilder();
        switch (state) {
            case "ready":
                b.append("Ready: the environment is "
                    + "installed and whole.");
                break;
            case "broken":
                b.append("Broken: some installed package "
                    + "files are missing. Update & repair "
                    + "reinstalls them.");
                break;
            default:
                b.append("Not installed yet. Install the "
                    + "core set to get bash and git.");
                break;
        }
        int count = o.optInt("package_count", 0);
        if (count > 0) {
            b.append("\nPackages: ").append(count);
            JSONArray installed = o.optJSONArray("installed");
            if (installed != null && installed.length() > 0) {
                b.append(" (");
                for (int i = 0; i < installed.length(); i++) {
                    if (i > 0) b.append(", ");
                    b.append(installed.optString(i, ""));
                }
                b.append(")");
            }
            b.append("\nSize on disk: ")
                .append(o.optLong("prefix_bytes", 0))
                .append(" bytes in ")
                .append(o.optInt("prefix_files", 0))
                .append(" files");
        }
        JSONArray broken = o.optJSONArray("broken");
        if (broken != null && broken.length() > 0) {
            b.append("\nBroken: ");
            for (int i = 0; i < broken.length(); i++) {
                if (i > 0) b.append(", ");
                b.append(broken.optString(i, ""));
            }
        }
        if (o.optBoolean("abi_mismatch", false)) {
            b.append("\nThis copy was provisioned for a "
                + "different processor type, so its "
                + "programs cannot run here. Update & "
                + "repair reinstalls them for this phone.");
        }
        statusView.setText(b.toString());
    }

    /** Bring the bar in line with the install's real
     *  progress: its true percent while bytes land, an
     *  honest numberless bar in the other phases, hidden
     *  when nothing is running. */
    private void syncProgressBar() {
        if (!installing) {
            progressBar.setVisibility(android.view.View.GONE);
            return;
        }
        progressBar.setVisibility(android.view.View.VISIBLE);
        int pct = LinuxEnv.downloadPercent();
        if (pct >= 0) {
            progressBar.setPercent(pct);
        } else {
            progressBar.setIndeterminate(true);
        }
    }

    private void install(final String set) {
        if (installing) return;
        installing = true;
        progressView.setText("Starting the install...");
        syncProgressBar();
        LinuxEnv.installAsync(set, new LinuxEnv.InstallCallback() {
            @Override
            public void onProgress(final String line) {
                runOnUiThread(() -> {
                    if (!line.isEmpty()) progressView.setText(line);
                    syncProgressBar();
                });
            }

            @Override
            public void onDone(final boolean ok,
                    final String detail) {
                runOnUiThread(() -> {
                    installing = false;
                    progressView.setText(detail);
                    syncProgressBar();
                    refresh();
                    // The tree changed: the shell-tier
                    // copy follows it (0.36.143).
                    if (ok) driveDeployQuietly();
                });
            }
        });
    }

    private void driveDeployQuietly() {
        try {
            ShellTierDeploy.ensureAsync(this, null);
        } catch (Throwable t) {
            Core.nativeDiag("shell tier deploy: post-install "
                + "drive failed: " + t.getClass().getSimpleName());
        }
    }

    private void update() {
        if (installing) return;
        installing = true;
        progressView.setText("Starting the update...");
        syncProgressBar();
        LinuxEnv.updateAsync(new LinuxEnv.InstallCallback() {
            @Override
            public void onProgress(final String line) {
                runOnUiThread(() -> {
                    if (!line.isEmpty()) progressView.setText(line);
                    syncProgressBar();
                });
            }

            @Override
            public void onDone(final boolean ok,
                    final String detail) {
                runOnUiThread(() -> {
                    installing = false;
                    progressView.setText(detail);
                    syncProgressBar();
                    refresh();
                    if (ok) driveDeployQuietly();
                });
            }
        });
    }

    private void uninstall() {
        if (installing) return;
        progressView.setText("Removing the environment...");
        new Thread(() -> {
            boolean ok = false;
            String detail = "The environment could not "
                + "be removed.";
            try {
                String out = Core.nativeLinuxEnvUninstallJson();
                JSONObject o = new JSONObject(out == null ? "" : out);
                ok = o.optBoolean("ok", false);
                detail = o.optString("detail", detail);
            } catch (Throwable t) {
                Core.nativeDiag("linux env screen: remove "
                    + "failed: " + t.getClass().getSimpleName());
            }
            final String shown = detail;
            runOnUiThread(() -> {
                progressView.setText(shown);
                refresh();
            });
        }, "linux-env-remove").start();
    }
}
