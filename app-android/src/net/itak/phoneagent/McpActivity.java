package net.itak.phoneagent;

import android.os.Bundle;
import android.text.InputType;
import android.view.View;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

/**
 * Connected tools: the MCP servers screen.
 *
 * Lists the MCP (Model Context Protocol) servers the
 * user configured, each with the state its last
 * connection attempt reached and how many tools its
 * discovery returned. A server that has not answered
 * shows no tools: nothing here or in the core claims a
 * capability for a server that has not answered a real
 * discovery round trip.
 *
 * Add takes a paste: the standard mcpServers JSON, one
 * server object, or a claude mcp add line. Test is the
 * explicit probe: connect, discover, report, disconnect.
 * All MCP logic lives in Rust (pa-mcp-client); this
 * screen only moves strings across the Core seam. A
 * paste can carry header values, so it is never logged.
 */
public class McpActivity extends ForgeBaseActivity {

    private EditText pasteField;
    private TextView note;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        buildChrome("Connected tools");
        content.addView(bodyText(
            "MCP servers lend their tools to your agent. "
                + "A server's tools appear only after it "
                + "answers a discovery round trip, and "
                + "every MCP tool call asks first, like "
                + "every other tool that acts on the "
                + "world."));
        pasteField = pasteField();
        content.addView(pasteField);
        TextView add = primaryBtn("Add server");
        add.setOnClickListener(v -> addServer());
        content.addView(add);
        note = statusText();
        content.addView(note);
        refresh();
    }

    private EditText pasteField() {
        EditText input = new EditText(this);
        input.setBackground(UiTheme.roundedEdge(this,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_INPUT, false));
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint("Paste an mcpServers JSON or a "
            + "claude mcp add line");
        input.setSingleLine(false);
        input.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        input.setMinLines(3);
        input.setTextSize(UiTheme.TEXT_BODY);
        int h = UiTheme.dp(this, UiTheme.PAD_CARD);
        int v = UiTheme.dp(this, UiTheme.GAP);
        input.setPadding(h, v, h, v);
        input.setLayoutParams(gapped());
        return input;
    }

    private void addServer() {
        String paste = pasteField.getText().toString();
        if (paste.trim().isEmpty()) {
            note.setText("Paste a server definition first.");
            return;
        }
        note.setText("Adding...");
        new Thread(() -> {
            String result = Core.nativeMcpAddJson(paste);
            runOnUiThread(() -> {
                try {
                    JSONObject o = new JSONObject(result);
                    if (o.optBoolean("ok")) {
                        pasteField.setText("");
                        note.setText("Added: "
                            + o.optJSONArray("added"));
                    } else {
                        note.setText(o.optString("error",
                            "That paste did not parse."));
                    }
                } catch (Throwable t) {
                    note.setText("Adding failed.");
                }
                refreshListOnly();
            });
        }).start();
    }

    /** Reload the server list on a background thread:
     *  the read can reconnect servers that connected
     *  before, which is network and process work. */
    private void refresh() {
        new Thread(() -> {
            String json = Core.nativeMcpServersJson();
            runOnUiThread(() -> render(json));
        }).start();
    }

    private void refreshListOnly() {
        refresh();
    }

    private void render(String json) {
        // Drop every row after the fixed head (intro,
        // paste field, add button, note): child indexes
        // 4 and up are server rows.
        while (content.getChildCount() > 4) {
            content.removeViewAt(4);
        }
        try {
            JSONObject root = new JSONObject(json);
            if (!root.optBoolean("enabled", true)) {
                content.addView(bodyText(
                    "MCP tools are turned off in settings "
                        + "(tools_mcp_enabled), so no server "
                        + "is connected."));
                return;
            }
            JSONArray servers = root.optJSONArray("servers");
            if (servers == null || servers.length() == 0) {
                content.addView(bodyText(
                    "No MCP servers yet. Paste a server "
                        + "definition above to add one."));
                return;
            }
            JSONArray tools = root.optJSONArray("tools");
            for (int i = 0; i < servers.length(); i++) {
                JSONObject s = servers.getJSONObject(i);
                content.addView(serverRow(s, tools));
            }
        } catch (Throwable t) {
            content.addView(bodyText(
                "The server list could not be read."));
        }
    }

    private LinearLayout serverRow(JSONObject s,
            JSONArray tools) {
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.VERTICAL);
        row.setLayoutParams(gapped());
        String name = s.optString("name");
        String state = s.optString("state",
            "not_connected");
        int count = s.optInt("tool_count", 0);
        StringBuilder head = new StringBuilder();
        head.append(name).append("  (")
            .append(s.optString("kind")).append(")\n")
            .append(s.optString("target")).append("\n");
        if (!s.optBoolean("enabled", true)) {
            head.append("Turned off.");
        } else if ("connected".equals(state)) {
            head.append("Connected, ").append(count)
                .append(count == 1 ? " tool." : " tools.");
        } else if ("auth".equals(state)) {
            head.append("Needs authorization. This build "
                + "cannot complete the server's sign-in "
                + "flow yet, so it offers no tools.");
        } else if ("failed".equals(state)) {
            head.append("Not connected.");
            String error = s.optString("error", "");
            if (!error.isEmpty()) {
                head.append(" ").append(error);
            }
        } else {
            head.append("Not connected yet. Test it to "
                + "see its tools.");
        }
        row.addView(bodyText(head.toString()));
        if (tools != null) {
            StringBuilder names = new StringBuilder();
            for (int i = 0; i < tools.length(); i++) {
                JSONObject t = tools.optJSONObject(i);
                if (t != null && name.equals(
                        t.optString("server"))) {
                    if (names.length() > 0) {
                        names.append(", ");
                    }
                    names.append(t.optString("name"));
                }
            }
            if (names.length() > 0) {
                row.addView(bodyText("Tools: " + names));
            }
        }
        LinearLayout buttons = new LinearLayout(this);
        buttons.setOrientation(LinearLayout.HORIZONTAL);
        TextView test = secondaryBtn("Test");
        test.setOnClickListener(v -> testServer(name));
        buttons.addView(test);
        TextView toggle = secondaryBtn(s.optBoolean(
            "enabled", true) ? "Turn off" : "Turn on");
        toggle.setOnClickListener(v -> {
            boolean next = !s.optBoolean("enabled", true);
            new Thread(() -> {
                Core.nativeMcpSetEnabled(name, next);
                runOnUiThread(this::refreshListOnly);
            }).start();
        });
        buttons.addView(toggle);
        TextView remove = secondaryBtn("Remove");
        remove.setOnClickListener(v -> {
            new Thread(() -> {
                Core.nativeMcpRemoveJson(name);
                runOnUiThread(this::refreshListOnly);
            }).start();
        });
        buttons.addView(remove);
        row.addView(buttons);
        return row;
    }

    private void testServer(String name) {
        note.setText("Testing " + name + "...");
        new Thread(() -> {
            String result = Core.nativeMcpTestJson(name);
            runOnUiThread(() -> {
                try {
                    JSONObject o = new JSONObject(result);
                    String state = o.optString("state");
                    if ("connected".equals(state)) {
                        JSONArray tools = o.optJSONArray(
                            "tools");
                        StringBuilder names =
                            new StringBuilder();
                        if (tools != null) {
                            for (int i = 0; i < tools
                                    .length(); i++) {
                                if (names.length() > 0) {
                                    names.append(", ");
                                }
                                names.append(tools
                                    .getJSONObject(i)
                                    .optString("name"));
                            }
                        }
                        note.setText(name + ": connected, "
                            + o.optInt("tool_count")
                            + " tools: " + names);
                    } else {
                        String error = o.optString("error",
                            "");
                        note.setText(name + ": " + state
                            + (error.isEmpty() ? ""
                                : ". " + error));
                    }
                } catch (Throwable t) {
                    note.setText(name + ": test failed.");
                }
                refreshListOnly();
            });
        }).start();
    }
}
