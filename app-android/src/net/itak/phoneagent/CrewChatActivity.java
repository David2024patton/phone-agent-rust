package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.os.Bundle;
import android.view.View;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.Spinner;
import android.widget.TextView;

import org.json.JSONObject;

import java.util.ArrayList;
import java.util.List;

/**
 * The crew thread surface (Phase 22 Step 3): watch the
 * exchange, address one Pro or the whole crew, and
 * interject. Every message renders with its speaker's
 * name: David's own under the crew config's David
 * label, each Pro's reply under that Pro's name, and
 * system notes (like the turn cap note) as plain notes.
 * The composer carries the address pick: the whole crew
 * or one named Pro. Sending runs the exchange through
 * CrewExchangeDriver; Stop ends it between turns.
 *
 * The thread is a crew thread in the same thread store
 * every chat uses, so it reads back exactly, speakers
 * intact, after any relaunch.
 */
public class CrewChatActivity extends Activity {

    public static final String EXTRA_CREW_ID = "crew_id";
    public static final String EXTRA_THREAD_ID = "thread_id";

    private Crews.Crew crew;
    private Pals.State pros;
    private ChatStore.ThreadData thread;
    private CrewExchangeDriver driver;
    private LinearLayout messagesHost;
    private ScrollView scroll;
    private EditText composer;
    private Spinner addressPick;
    private Button sendButton;
    private Button stopButton;
    private TextView statusLine;
    private String davidLabel = "You";
    private String addressAllLabel = "Whole crew";
    private final List<String> pickIds = new ArrayList<>();

    public static void open(android.content.Context ctx, String crewId,
                            String threadId) {
        Intent i = new Intent(ctx, CrewChatActivity.class);
        i.putExtra(EXTRA_CREW_ID, crewId == null ? "" : crewId);
        i.putExtra(EXTRA_THREAD_ID, threadId == null ? "" : threadId);
        ctx.startActivity(i);
    }

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);
        String crewId = getIntent() == null ? ""
            : getIntent().getStringExtra(EXTRA_CREW_ID);
        String threadId = getIntent() == null ? ""
            : getIntent().getStringExtra(EXTRA_THREAD_ID);
        if (crewId == null) crewId = "";
        if (threadId == null) threadId = "";
        crew = Crews.load(this).find(crewId);
        pros = Pals.load(this);
        readConfig();
        if (crew == null) {
            finish();
            return;
        }
        thread = findOrCreateThread(threadId);

        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);

        root.addView(BackBar.build(this, crew.name,
            UiTheme.COLOR_TEXT));

        StringBuilder table = new StringBuilder("At the table: ");
        for (int i = 0; i < crew.memberIds.size(); i++) {
            if (i > 0) table.append(", ");
            Pals.Pal p = pros.find(crew.memberIds.get(i));
            table.append(p == null ? crew.memberIds.get(i) : p.name);
        }
        TextView tableLine = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        tableLine.setText(table.toString());
        root.addView(withGap(tableLine));

        statusLine = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        root.addView(withGap(statusLine));

        scroll = new ScrollView(this);
        messagesHost = new LinearLayout(this);
        messagesHost.setOrientation(LinearLayout.VERTICAL);
        scroll.addView(messagesHost);
        root.addView(scroll, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));

        LinearLayout pickRow = new LinearLayout(this);
        pickRow.setOrientation(LinearLayout.HORIZONTAL);
        TextView pickLabel = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        pickLabel.setText("Speak to:");
        pickRow.addView(pickLabel);
        addressPick = new Spinner(this);
        List<String> pickLabels = new ArrayList<>();
        pickLabels.add(addressAllLabel);
        pickIds.add("");
        for (String id : crew.memberIds) {
            Pals.Pal p = pros.find(id);
            pickLabels.add(p == null ? id : p.name);
            pickIds.add(id);
        }
        ArrayAdapter<String> adapter = new ArrayAdapter<>(this,
            android.R.layout.simple_spinner_item, pickLabels);
        adapter.setDropDownViewResource(
            android.R.layout.simple_spinner_dropdown_item);
        addressPick.setAdapter(adapter);
        pickRow.addView(addressPick, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        root.addView(withGap(pickRow));

        composer = new EditText(this);
        composer.setHint("Message the crew, or name one Pro");
        composer.setMaxLines(4);
        root.addView(withGap(composer));

        LinearLayout actions = new LinearLayout(this);
        actions.setOrientation(LinearLayout.HORIZONTAL);
        sendButton = UiTheme.primaryButton(this, "Send");
        sendButton.setOnClickListener(v -> send());
        actions.addView(sendButton, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        stopButton = UiTheme.secondaryButton(this, "Stop");
        stopButton.setEnabled(false);
        stopButton.setOnClickListener(v -> {
            if (driver != null) driver.stop();
        });
        LinearLayout.LayoutParams slp = new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        slp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        actions.addView(stopButton, slp);
        root.addView(withGap(actions));

        setContentView(root);

        ChatEngine engine = App.get(this).engine();
        driver = new CrewExchangeDriver(this, engine, crew, pros,
            thread, new CrewExchangeDriver.DriverUi() {
                @Override public void onThreadChanged() {
                    runOnUiThread(() -> render());
                }
                @Override public void onExchangeRunning(
                        boolean running) {
                    runOnUiThread(() -> {
                        stopButton.setEnabled(running);
                        // Send stays enabled while the
                        // crew talks: a message sent mid
                        // exchange is David's interjection,
                        // which the driver queues and
                        // delivers as the next round.
                        statusLine.setText(running
                            ? "The crew is talking."
                            : "The exchange has settled.");
                    });
                }
                @Override public void onPhase(int phase) {}
            });
        render();
        ensureEngine(engine);
    }

    private void readConfig() {
        try {
            String json = Core.nativeCrewConfigJson();
            if (json == null || json.trim().isEmpty()) return;
            JSONObject o = new JSONObject(json.trim());
            String d = o.optString("davidLabel", "");
            if (!d.isEmpty()) davidLabel = d;
            String a = o.optString("addressAllLabel", "");
            if (!a.isEmpty()) addressAllLabel = a;
        } catch (Throwable ignored) {}
    }

    private ChatStore.ThreadData findOrCreateThread(String threadId) {
        if (!threadId.isEmpty()) {
            ChatStore.ThreadData t = ChatStore.load(this, threadId);
            if (t != null) return t;
        }
        for (ChatStore.ThreadData summary : ChatStore.list(this)) {
            if (ChatStore.isCrew(summary)
                    && crew.id.equals(summary.crewId)) {
                ChatStore.ThreadData t = ChatStore.load(this,
                    summary.id);
                if (t != null) return t;
            }
        }
        ChatStore.ThreadData t = ChatStore.createCrew(crew.id,
            crew.name, "");
        ChatStore.save(this, t);
        return t;
    }

    /**
     * The crew turns ride the shared engine. When it does
     * not hold the global selection yet, load it, the same
     * settle the chat screen performs at open.
     */
    private void ensureEngine(ChatEngine engine) {
        if (engine.isReady()) {
            statusLine.setText("The crew is ready.");
            return;
        }
        ModelEntry entry = ModelScope.globalEntry(this, null);
        if (entry == null) {
            statusLine.setText("No model is selected yet. "
                + "Pick one in a chat first, then come back.");
            return;
        }
        statusLine.setText("Loading the model...");
        engine.loadEntry(this, entry, ok -> runOnUiThread(() ->
            statusLine.setText(ok ? "The crew is ready."
                : "The model failed to load.")));
    }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        v.setLayoutParams(lp);
        return v;
    }

    private String speakerLabel(ChatStore.Msg m) {
        if ("system".equals(m.role)) return "";
        if (Crews.SPEAKER_DAVID.equals(m.speaker)) return davidLabel;
        if (m.speaker != null && !m.speaker.isEmpty()) {
            Pals.Pal p = pros.find(m.speaker);
            return p == null ? m.speaker : p.name;
        }
        return ChatRunner.ROLE_USER.equals(m.role) ? davidLabel : "";
    }

    private void render() {
        if (messagesHost == null || thread == null) return;
        messagesHost.removeAllViews();
        // Re-read the thread so a reply stored by the
        // driver shows with its speaker, exactly as it
        // will read back after a relaunch.
        ChatStore.ThreadData fresh = ChatStore.load(this, thread.id);
        // Render from a copy: the driver's turn thread
        // appends to the live list while this runs, and
        // iterating it directly (or clearing and refilling
        // it here) races that append.
        java.util.List<ChatStore.Msg> msgs =
            new java.util.ArrayList<ChatStore.Msg>(
                fresh != null ? fresh.messages : thread.messages);
        for (ChatStore.Msg m : msgs) {
            String label = speakerLabel(m);
            if (!label.isEmpty()) {
                TextView who = UiTheme.text(this,
                    UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, true);
                who.setText(label);
                messagesHost.addView(withGap(who));
            }
            TextView body = UiTheme.text(this, UiTheme.TEXT_BODY,
                UiTheme.COLOR_TEXT, false);
            body.setText(m.text == null ? "" : m.text);
            messagesHost.addView(body);
        }
        scroll.post(() -> scroll.fullScroll(View.FOCUS_DOWN));
    }

    private void send() {
        if (driver == null) return;
        String text = composer.getText() == null
            ? "" : composer.getText().toString().trim();
        if (text.isEmpty()) return;
        int pos = addressPick.getSelectedItemPosition();
        String pick = pos > 0 && pos < pickIds.size()
            ? pickIds.get(pos) : null;
        if (pick != null && pick.isEmpty()) pick = null;
        if (driver.sendDavid(text, pick)) {
            composer.setText("");
        }
    }
}
