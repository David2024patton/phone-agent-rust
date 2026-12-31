package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.text.Editable;
import android.text.TextWatcher;
import android.view.Gravity;
import android.view.View;
import android.widget.EditText;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import org.json.JSONObject;

/**
 * The 07 workspace surface: the home screen that sits behind the
 * drawer. Top bar (hamburger, model chip, and the overflow slot
 * in the same shapes the chat screen uses; the thinking control
 * lives in the model picker since 0.36.4, and the folder and
 * GitHub shortcut slots are gone), the workspace selector row,
 * the large AlphaAide emblem, the headline and subtitle, the
 * 2 by 2 suggestion grid, and the bottom composer. Every action
 * hands back to the Host, which HomeActivity implements; this
 * file only builds and wires views. The reference's donation
 * banner and Discord link are the other product's content and
 * are not built here.
 *
 * The empty state follows the mode the build is asked
 * for (0.36.136: each room's screen is built in its own
 * mode, so both can stand at once; the stored home mode
 * build remains for callers that only know "the home
 * surface"). Code mode keeps the build starters exactly
 * as they have always rendered. Chat mode shows the
 * active Pal's name,
 * description, avatar, and starters when the Pal carries
 * starters of its own; otherwise it shows the plain Chat
 * headline and four starters that prefill the composer
 * instead of sending. In both modes the starters block hides
 * while the composer holds text and returns when it clears.
 */
public final class HomeSurface {
    private HomeSurface() {}

    public interface Host {
        void onOpenDrawer();
        void onOpenModelPicker();
        void onOpenOverflow();
        /** A suggestion card tap: the text starts a new chat as its first sent message. */
        void onSuggestion(String text);
        /** Composer send: the typed text starts a new chat as its first sent message. */
        void onComposerSend(String text);
        /** The current model's pill label (ModelEntry.pillLabel), or "No model". */
        String modelShortName();
        boolean hasModel();
    }

    // The compact top bar (0.36.13, David's call: smaller):
    // 40 dp tall with 36 dp buttons, scoped to this bar only.
    // The shared UiTheme.ICON_BTN stays 44 for the composer
    // and every other button in the app.
    private static final int TOP_BAR_H = 40;
    private static final int TOP_BAR_BTN = 36;
    // Mirror of the hero_emblem_size_dp config default,
    // used only when the config cannot be read.
    private static final int FALLBACK_BADGE_DP = 192;
    private static final int SUGGESTION_PAD = 14;
    private static final int SECTION_GAP = 22;
    // The drawer Saved chip, mirroring the Archived chip in
    // HomeRows (48 dp tall pill, 16 dp side padding, 20 dp
    // glyph) so the two collection chips sit as a pair.
    private static final int SAVED_CHIP_H = 48;
    private static final int SAVED_CHIP_PAD_H = 16;
    private static final int SAVED_ICON = 20;

    /** The explore card's text, named so HomeActivity can
     *  tell a tap on this card from typed text that happens
     *  to read the same. */
    public static final String EXPLORE_SUGGESTION = "Explore my workspace and summarize it";

    // The four suggestion cards, in the reference's order and words.
    private static final String[] SUGGESTIONS = {
        "Create a Python hello world and run it",
        EXPLORE_SUGGESTION,
        "Build a simple HTML landing page",
        "Set up a new project with a README",
    };

    private static final String CHAT_HEADLINE = "What is on your mind?";
    private static final String CHAT_SUBTITLE =
        "Pick a starter below or just start typing.";

    /**
     * One empty state starter card: the label the card shows,
     * the text it acts on, whether a tap sends that text as a
     * new chat's first message or only prefills the composer
     * with it, and the icon resource drawn as the card's mark
     * (zero draws no mark, the Code grid's shape).
     */
    private static final class Starter {
        final String label;
        final String text;
        final boolean send;
        final int icon;

        Starter(String label, String text, boolean send, int icon) {
            this.label = label;
            this.text = text;
            this.send = send;
            this.icon = icon;
        }
    }

    // The four default Chat starters, in the reference's order.
    // Every one prefills the composer and sends nothing.
    private static final Starter[] CHAT_STARTERS = {
        new Starter("Explain a tricky topic simply",
            "Explain this to me simply:", false, R.drawable.ic_book),
        new Starter("Help me brainstorm an idea",
            "Help me brainstorm ideas for", false, R.drawable.ic_bolt),
        new Starter("Help me write a clear message",
            "Help me write a clear message to", false,
            R.drawable.ic_compose),
        new Starter("Help me think something through",
            "Help me think through", false, R.drawable.ic_chat),
    };

    /**
     * The drawable for a Pal avatar key (Pals.AVATARS). The
     * spark key, and any key this build does not know, draws
     * the star.
     */
    private static int palAvatarIcon(String avatar) {
        if ("study".equals(avatar)) return R.drawable.ic_book;
        if ("write".equals(avatar)) return R.drawable.ic_compose;
        if ("research".equals(avatar)) return R.drawable.ic_chart_search;
        if ("idea".equals(avatar)) return R.drawable.ic_bolt;
        if ("travel".equals(avatar)) return R.drawable.ic_plane;
        return R.drawable.ic_star;
    }

    /**
     * One built surface's live seams: the composer views
     * and the dictation controller the static entry points
     * below (refreshLock, forwardPermissionResult) reach.
     * Since 0.36.136 the two rooms are two screens, both
     * alive in the home container at once, so each room's
     * surface registers its own seams at build time; the
     * live set names the room on screen (the host calls
     * activate on every room switch), and the static
     * entry points act on that one. Before 0.36.136 one
     * surface existed at a time and plain statics held
     * these; two live surfaces made per-room sets
     * necessary, or a lock refresh or a microphone grant
     * could land on the hidden room's surface.
     */
    private static final class Seams {
        EditText input;
        View lockBtn;
        ImageView lockIcon;
        VoiceController voice;
        ImageView micIcon;
    }

    private static Seams chatSeams;
    private static Seams codeSeams;
    private static Seams liveSeams;

    /** Point the static entry points at the named room's
     *  surface. Called by the host whenever it shows a
     *  room, so the seams always name the surface the
     *  user is looking at. A room whose surface is not
     *  built yet keeps the previous live set until its
     *  build registers its own. */
    public static void activate(boolean chat) {
        Seams s = chat ? chatSeams : codeSeams;
        if (s != null) liveSeams = s;
    }

    /**
     * The drawer's Saved collection row, in the harness
     * SidebarCollectionButtons shape: a bookmark chip labeled
     * Saved carrying the live count of saved answers, sitting
     * in the drawer's collection area beside the Archived
     * chip. Like the harness, the row only exists while
     * something is saved, so it returns null at zero and the
     * caller adds it only when non-null. The drawer itself is
     * built by HomeActivity, which owns the slot; this builder
     * lives here so the surface module owns the row. The
     * count is read from SavedStore at build time, and the
     * drawer body rebuilds on resume and on list changes, so
     * the count stays live. Tapping opens SavedActivity.
     */
    public static View savedRow(final Activity act) {
        int count = SavedStore.list(act).size();
        if (count == 0) return null;
        LinearLayout chip = new LinearLayout(act);
        chip.setOrientation(LinearLayout.HORIZONTAL);
        chip.setGravity(Gravity.CENTER_VERTICAL);
        chip.setBackground(UiTheme.pill(act, UiTheme.COLOR_SEG_SELECTED));
        int h = UiTheme.dp(act, SAVED_CHIP_PAD_H);
        chip.setPadding(h, 0, h, 0);
        chip.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            UiTheme.dp(act, SAVED_CHIP_H)));
        chip.addView(UiTheme.iconView(act, R.drawable.ic_book,
            SAVED_ICON, UiTheme.COLOR_TEXT));
        TextView label = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        label.setText("Saved");
        LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        llp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        label.setLayoutParams(llp);
        chip.addView(label);
        TextView countView = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        countView.setText(String.valueOf(count));
        LinearLayout.LayoutParams clp2 = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp2.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        countView.setLayoutParams(clp2);
        chip.addView(countView);
        chip.setContentDescription("Saved answers, " + count);
        chip.setOnClickListener(v ->
            act.startActivity(new Intent(act, SavedActivity.class)));
        return chip;
    }

    /**
     * The Assistant home's Drafts row (Phase 21 step 4):
     * a chip in the savedRow shape carrying the drafts
     * label from the core's named setting and the live
     * count of drafts held for a tap, sitting beside
     * where the morning brief card will live, above the
     * starters. Like the Saved row, it only exists while
     * something is held, so it returns null at zero (and
     * when drafts are switched off) and the caller adds
     * it only when non-null. The count is read from the
     * core at build time, and the surface rebuilds on
     * resume, so the count stays live. Tapping opens
     * DraftsActivity.
     */
    public static View draftsRow(final Activity act) {
        String label = "Drafts";
        int count = 0;
        try {
            JSONObject json = new JSONObject(Core.nativeDraftsJson());
            if (!json.optBoolean("enabled", true)) return null;
            label = json.optString("label", label);
            count = json.optInt("open_count", 0);
        } catch (Throwable ignored) {
            return null;
        }
        if (count == 0) return null;
        LinearLayout chip = new LinearLayout(act);
        chip.setOrientation(LinearLayout.HORIZONTAL);
        chip.setGravity(Gravity.CENTER_VERTICAL);
        chip.setBackground(UiTheme.pill(act, UiTheme.COLOR_SEG_SELECTED));
        int h = UiTheme.dp(act, SAVED_CHIP_PAD_H);
        chip.setPadding(h, 0, h, 0);
        chip.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            UiTheme.dp(act, SAVED_CHIP_H)));
        chip.addView(UiTheme.iconView(act, R.drawable.ic_compose,
            SAVED_ICON, UiTheme.COLOR_TEXT));
        TextView labelView = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        labelView.setText(label);
        LinearLayout.LayoutParams llp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        llp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        labelView.setLayoutParams(llp);
        chip.addView(labelView);
        TextView countView = UiTheme.text(act, UiTheme.TEXT_BODY,
            UiTheme.COLOR_MUTED, false);
        countView.setText(String.valueOf(count));
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        countView.setLayoutParams(clp);
        chip.addView(countView);
        chip.setContentDescription(label + ", " + count + " waiting");
        chip.setOnClickListener(v ->
            act.startActivity(new Intent(act, DraftsActivity.class)));
        // Center the chip in its row.
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER);
        row.addView(chip);
        return row;
    }

    // The composer's dictation controller (Phase 13 part
    // one) lives in the surface's Seams, rebuilt with the
    // surface and bound to its input; a rebuild replaces
    // it, stopping any dictation the old one was running
    // first.

    /**
     * The permission-result seam for the surface's controller:
     * the hosting activity forwards its
     * onRequestPermissionsResult here. HomeActivity, which
     * hosts this surface, forwards its result, and so does
     * MainActivity, so a microphone grant resumes the
     * dictation that asked for it on either surface.
     */
    public static boolean forwardPermissionResult(int requestCode,
            String[] permissions, int[] grantResults) {
        return liveSeams != null && liveSeams.voice != null
            && liveSeams.voice.onRequestPermissionsResult(
                requestCode, permissions, grantResults);
    }

    /** Rebuild the permission lock face after the sheet changes the rung. */
    public static void refreshLock(Activity act) {
        if (liveSeams == null || liveSeams.lockBtn == null
                || liveSeams.lockIcon == null) return;
        int rung = UiSettings.rung(act);
        liveSeams.lockBtn.setBackground(UiTheme.pill(act, UiTheme.COLOR_EDGE));
        if (rung == UiSettings.RUNG_FULL_ACCESS) {
            liveSeams.lockIcon.setImageResource(R.drawable.ic_lock_open);
            liveSeams.lockIcon.setColorFilter(UiTheme.COLOR_WARNING);
        } else if (rung == UiSettings.RUNG_FULL_AUTO) {
            liveSeams.lockIcon.setImageResource(R.drawable.ic_bolt);
            liveSeams.lockIcon.setColorFilter(UiTheme.COLOR_ACCENT);
        } else {
            liveSeams.lockIcon.setImageResource(R.drawable.ic_lock);
            liveSeams.lockIcon.setColorFilter(UiTheme.COLOR_MUTED);
        }
    }

    /** Build the surface for the stored home mode. Kept
     *  for callers that only know "the home surface"; the
     *  two-screen host builds each room's screen through
     *  the mode-named build below. */
    public static LinearLayout build(final Activity act, final Host host) {
        return build(act, host,
            UiSettings.homeMode(act) == UiSettings.MODE_CHAT);
    }

    /**
     * Build one room's home screen (0.36.136: Assistant
     * and Code are two different screens). The mode is
     * named by the caller, not read from the stored home
     * mode, so both rooms' screens can stand built at
     * once, each in its own shape. The build registers
     * the surface's seams under its room and makes them
     * live; the host re-points the live set with
     * activate whenever it shows the other room.
     */
    public static LinearLayout build(final Activity act, final Host host,
                                     boolean chat) {
        Pals.Pal pal = Pals.active(act);
        Seams seams = new Seams();

        // The composer is built first, ahead of its place in
        // the layout, so the starters grid can reach its input
        // for prefill taps and the hide while typing watcher.
        // The views are still added to the root in their
        // on-screen order below.
        LinearLayout composerBar = composer(act, host, seams,
            chat ? chatSeams : codeSeams);
        if (chat) {
            chatSeams = seams;
        } else {
            codeSeams = seams;
        }
        liveSeams = seams;
        final EditText input = seams.input;

        String headlineText;
        String subtitleText;
        View hero;
        LinearLayout starters;
        if (chat) {
            boolean palNamed = pal != null && pal.name != null
                && !pal.name.trim().isEmpty();
            boolean palDescribed = pal != null && pal.description != null
                && !pal.description.trim().isEmpty();
            headlineText = palNamed ? pal.name : CHAT_HEADLINE;
            subtitleText = palDescribed ? pal.description : CHAT_SUBTITLE;
            hero = pal != null ? palBadge(act, pal) : badge(act);
            starters = starterGrid(act, host, input,
                chatStarters(pal));
        } else {
            headlineText = "What do you want to build?";
            subtitleText = "Start with an idea or create a new project.";
            hero = badge(act);
            starters = starterGrid(act, host, input, codeStarters());
        }
        watchComposerText(input, starters);

        LinearLayout root = new LinearLayout(act);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(act, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        root.addView(topBar(act, host));
        root.addView(selectorRow(act, host), gapLp(act, SECTION_GAP));
        root.addView(hero, gapLp(act, SECTION_GAP));
        TextView headline = UiTheme.text(act, UiTheme.TEXT_HEADLINE,
            UiTheme.COLOR_TEXT, true);
        headline.setText(headlineText);
        headline.setGravity(Gravity.CENTER);
        root.addView(headline, gapLp(act, UiTheme.GAP));
        TextView subtitle = UiTheme.text(act, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        subtitle.setText(subtitleText);
        subtitle.setGravity(Gravity.CENTER);
        root.addView(subtitle, gapLp(act, 6));
        if (chat) {
            // The Drafts list lives in the Assistant home
            // beside the brief: a held drafts row shows
            // here while any draft waits for a tap.
            View drafts = draftsRow(act);
            if (drafts != null) root.addView(drafts, gapLp(act, UiTheme.GAP));
        }
        root.addView(starters, gapLp(act, SECTION_GAP));
        View spacer = new View(act);
        root.addView(spacer, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, 0, 1f));
        root.addView(composerBar, gapLp(act, UiTheme.GAP));
        refreshLock(act);
        return root;
    }

    /** The Code starters: label and text are the same words,
     *  every tap sends, and no card carries a mark. */
    private static Starter[] codeStarters() {
        Starter[] out = new Starter[SUGGESTIONS.length];
        for (int i = 0; i < SUGGESTIONS.length; i++) {
            out[i] = new Starter(SUGGESTIONS[i], SUGGESTIONS[i], true, 0);
        }
        return out;
    }

    /**
     * The Chat starters for this build. An active Pal carrying
     * starters of its own replaces the defaults entirely: each
     * starter string is both the card label and the sent text,
     * and the card's mark is the Pal's avatar icon. With no Pal,
     * or a Pal without starters, the four defaults answer.
     */
    private static Starter[] chatStarters(Pals.Pal pal) {
        if (pal != null && pal.starters != null) {
            java.util.List<Starter> own = new java.util.ArrayList<>();
            int icon = palAvatarIcon(pal.avatar);
            for (String s : pal.starters) {
                if (s == null || s.trim().isEmpty()) continue;
                own.add(new Starter(s, s, true, icon));
            }
            if (!own.isEmpty()) {
                return own.toArray(new Starter[0]);
            }
        }
        return CHAT_STARTERS;
    }

    /**
     * Hide the starters block while the composer input holds
     * text, and show it again once the input is empty. The
     * starting state is applied here, so a surface rebuilt over
     * a filled composer opens with the block already hidden.
     */
    private static void watchComposerText(final EditText input,
                                          final View block) {
        if (input == null || block == null) return;
        block.setVisibility(input.getText().length() == 0
            ? View.VISIBLE : View.GONE);
        input.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s,
                    int start, int before, int count) {}
            @Override public void afterTextChanged(Editable s) {
                block.setVisibility(s == null || s.length() == 0
                    ? View.VISIBLE : View.GONE);
            }
        });
    }

    private static LinearLayout.LayoutParams gapLp(Activity act, int gapDp) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(act, gapDp);
        return lp;
    }

    private static View iconButton(Activity act, int resId, int tint,
                                   View.OnClickListener click) {
        return iconButton(act, resId, tint, click, UiTheme.ICON_BTN);
    }

    private static View iconButton(Activity act, int resId, int tint,
                                   View.OnClickListener click,
                                   int sizeDp) {
        LinearLayout box = new LinearLayout(act);
        box.setGravity(Gravity.CENTER);
        box.setBackground(UiTheme.pill(act, UiTheme.COLOR_SURFACE));
        int s = UiTheme.dp(act, sizeDp);
        box.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        box.addView(UiTheme.iconView(act, resId, UiTheme.ICON_GLYPH, tint));
        if (click != null) box.setOnClickListener(click);
        return box;
    }

    private static View headerButton(Activity act, int resId,
                                     View.OnClickListener click) {
        View b = iconButton(act, resId, UiTheme.COLOR_TEXT, click,
            TOP_BAR_BTN);
        LinearLayout.LayoutParams lp = (LinearLayout.LayoutParams) b.getLayoutParams();
        lp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        b.setLayoutParams(lp);
        return b;
    }

    private static LinearLayout topBar(final Activity act, final Host host) {
        LinearLayout bar = new LinearLayout(act);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setLayoutParams(new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT, UiTheme.dp(act, TOP_BAR_H)));
        bar.addView(iconButton(act, R.drawable.ic_menu, UiTheme.COLOR_TEXT,
            v -> host.onOpenDrawer(), TOP_BAR_BTN));

        // Model chip: the current model's pill label plus a
        // chevron, one tap target for the model picker. The
        // chip fits its label instead of stretching across the
        // bar (David's order, 2026-12-24), capped at
        // MODEL_PILL_MAX_W, the same shape the chat header
        // pill carries.
        LinearLayout chip = new LinearLayout(act);
        chip.setOrientation(LinearLayout.HORIZONTAL);
        chip.setGravity(Gravity.CENTER_VERTICAL);
        chip.setBackground(UiTheme.pill(act, UiTheme.COLOR_SURFACE));
        int ch = UiTheme.dp(act, 10);
        int cv = UiTheme.dp(act, 5);
        chip.setPadding(ch, cv, ch, cv);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
        chip.setLayoutParams(clp);
        TextView name = UiTheme.text(act, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
        name.setText(host.modelShortName());
        name.setSingleLine(true);
        name.setEllipsize(android.text.TextUtils.TruncateAt.END);
        name.setMaxWidth(UiTheme.dp(act, UiTheme.MODEL_PILL_MAX_W));
        chip.addView(name, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));
        chip.addView(UiTheme.iconView(act, R.drawable.ic_chev_down,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED));
        chip.setOnClickListener(v -> host.onOpenModelPicker());
        bar.addView(chip);

        bar.addView(headerButton(act, R.drawable.ic_dots_v,
            v -> host.onOpenOverflow()));
        return bar;
    }

    private static LinearLayout selectorRow(final Activity act, final Host host) {
        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        row.setGravity(Gravity.CENTER);
        TextView name = UiTheme.text(act, UiTheme.TEXT_BODY, UiTheme.COLOR_TEXT, true);
        name.setText(UiSettings.workspaceName(act));
        row.addView(name);
        ImageView chev = UiTheme.iconView(act, R.drawable.ic_chev_down,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, UiTheme.ICON_GLYPH), UiTheme.dp(act, UiTheme.ICON_GLYPH));
        clp.leftMargin = UiTheme.dp(act, 4);
        chev.setLayoutParams(clp);
        row.addView(chev);
        // Workspace switching lives in the drawer's Tools card.
        row.setOnClickListener(v -> host.onOpenDrawer());
        return row;
    }

    // The hero mark: the vector twin of David's emblem
    // (EmblemTwin), filling a square sized by the named
    // hero_emblem_size_dp setting (read through
    // Core.nativeMultimodalConfigJson key
    // "heroEmblemSizeDp"; FALLBACK_BADGE_DP mirrors its
    // shipped default and is used only when the config
    // cannot be read). The twin draws inside fractions
    // of its view box, so the bigger box scales it.
    // The mark is the living HeroEmblemView: it draws the
    // twin alone on the background with nothing drawn
    // around it, and the twin's named pieces move on their
    // own in stepped mechanical increments while motion is
    // enabled (the hero_motion_enabled setting and the
    // system reduced-motion signal both still it; see
    // HeroEmblemView). His original artwork still serves
    // as the launcher icon and the onboarding mark.
    // Nothing else on the home moves.
    private static LinearLayout badge(Activity act) {
        LinearLayout wrap = new LinearLayout(act);
        wrap.setGravity(Gravity.CENTER);
        HeroEmblemView mark = new HeroEmblemView(act);
        int s = UiTheme.dp(act, heroEmblemSizeDp());
        mark.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        mark.setContentDescription("Alpha83");
        wrap.addView(mark);
        return wrap;
    }

    // Reads the hero_emblem_size_dp setting once per
    // badge build, in the same shape the readGate in
    // HeroEmblemView uses for the same JSON. A missing or
    // unreadable config, or a value that is not
    // positive, falls back to FALLBACK_BADGE_DP.
    private static int heroEmblemSizeDp() {
        int sizeDp = FALLBACK_BADGE_DP;
        try {
            String json = Core.nativeMultimodalConfigJson();
            if (json != null && !json.isEmpty()) {
                int configured = new JSONObject(json)
                    .optInt("heroEmblemSizeDp", FALLBACK_BADGE_DP);
                if (configured > 0) {
                    sizeDp = configured;
                }
            }
        } catch (Throwable t) {
            // A missing or unreadable config leaves the
            // fallback: the setting's shipped default.
            sizeDp = FALLBACK_BADGE_DP;
        }
        return sizeDp;
    }

    // The Chat hero mark for an active Pal: the Pal's avatar
    // icon in the same sized box the emblem fills, in place
    // of the emblem.
    private static LinearLayout palBadge(Activity act, Pals.Pal pal) {
        LinearLayout wrap = new LinearLayout(act);
        wrap.setGravity(Gravity.CENTER);
        ImageView mark = UiTheme.iconView(act, palAvatarIcon(pal.avatar),
            UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT);
        int s = UiTheme.dp(act, heroEmblemSizeDp());
        mark.setLayoutParams(new LinearLayout.LayoutParams(s, s));
        mark.setContentDescription(pal.name);
        wrap.addView(mark);
        return wrap;
    }

    /**
     * The starters grid: cards two to a row in the Code grid's
     * shape. A sending starter hands its text to the Host as a
     * new chat's first message. A prefill starter writes its
     * text plus one trailing space into the composer input,
     * puts the cursor at the end, and sends nothing; the hide
     * while typing watcher then takes the block away.
     */
    private static LinearLayout starterGrid(final Activity act,
            final Host host, final EditText input, Starter[] starters) {
        LinearLayout grid = new LinearLayout(act);
        grid.setOrientation(LinearLayout.VERTICAL);
        for (int i = 0; i < starters.length; i += 2) {
            LinearLayout row = new LinearLayout(act);
            row.setOrientation(LinearLayout.HORIZONTAL);
            if (i > 0) {
                LinearLayout.LayoutParams rlp = new LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT);
                rlp.topMargin = UiTheme.dp(act, UiTheme.GAP);
                row.setLayoutParams(rlp);
            }
            for (int c = 0; c < 2; c++) {
                int idx = i + c;
                if (idx >= starters.length) {
                    // An odd final starter keeps its half of
                    // the row: an empty cell holds the space.
                    View cell = new View(act);
                    LinearLayout.LayoutParams cellLp =
                        new LinearLayout.LayoutParams(
                            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
                    if (c > 0) cellLp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
                    cell.setLayoutParams(cellLp);
                    row.addView(cell);
                    continue;
                }
                final Starter starter = starters[idx];
                LinearLayout card = new LinearLayout(act);
                card.setOrientation(LinearLayout.VERTICAL);
                card.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
                    UiTheme.RADIUS_CARD));
                int p = UiTheme.dp(act, SUGGESTION_PAD);
                card.setPadding(p, p, p, p);
                LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
                    0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
                if (c > 0) clp.leftMargin = UiTheme.dp(act, UiTheme.GAP);
                card.setLayoutParams(clp);
                if (starter.icon != 0) {
                    card.addView(UiTheme.iconView(act, starter.icon,
                        UiTheme.ICON_GLYPH, UiTheme.COLOR_TEXT));
                }
                TextView t = UiTheme.text(act, UiTheme.TEXT_NOTE,
                    UiTheme.COLOR_TEXT, false);
                t.setText(starter.label);
                if (starter.icon != 0) {
                    LinearLayout.LayoutParams tlp =
                        new LinearLayout.LayoutParams(
                            LinearLayout.LayoutParams.WRAP_CONTENT,
                            LinearLayout.LayoutParams.WRAP_CONTENT);
                    tlp.topMargin = UiTheme.dp(act, UiTheme.GAP);
                    t.setLayoutParams(tlp);
                }
                card.addView(t);
                if (starter.send) {
                    card.setOnClickListener(
                        v -> host.onSuggestion(starter.text));
                } else {
                    card.setOnClickListener(v -> {
                        if (input == null) return;
                        input.setText(starter.text + " ");
                        input.setSelection(input.getText().length());
                        input.requestFocus();
                    });
                }
                row.addView(card);
            }
            grid.addView(row);
        }
        return grid;
    }

    // The bottom composer, in the chat screen's shape: plus sheet,
    // permission lock, text field, the dictation mic, and send.
    // The views and the dictation controller land in the
    // surface's own Seams; `replaced` is the seams of the
    // surface this build replaces (the same room rebuilt),
    // whose dictation stops before the new one takes over.
    private static LinearLayout composer(final Activity act, final Host host,
                                         final Seams seams,
                                         final Seams replaced) {
        LinearLayout bar = new LinearLayout(act);
        bar.setOrientation(LinearLayout.HORIZONTAL);
        bar.setGravity(Gravity.CENTER_VERTICAL);
        bar.setBackground(UiTheme.rounded(act, UiTheme.COLOR_SURFACE,
            UiTheme.RADIUS_INPUT));
        int barPad = UiTheme.dp(act, 6);
        bar.setPadding(barPad, barPad, barPad, barPad);

        final EditText input = new EditText(act);
        seams.input = input;
        input.setHint("Message\u2026");
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setTextSize(UiTheme.TEXT_BODY);
        input.setBackground(null);
        input.setPadding(UiTheme.dp(act, 8), 0, 0, 0);

        View plusBtn = iconButton(act, R.drawable.ic_plus, UiTheme.COLOR_ON_ACCENT,
            v -> PlusSheet.show(act, host.hasModel(), input.getText().toString()));
        // The plus button on the surface carries the accent fill,
        // like the chat screen's composer.
        plusBtn.setBackground(UiTheme.pill(act, UiTheme.COLOR_ACCENT));
        bar.addView(plusBtn);

        seams.lockBtn = new LinearLayout(act);
        ((LinearLayout) seams.lockBtn).setGravity(Gravity.CENTER);
        int lockSize = UiTheme.dp(act, UiTheme.ICON_BTN);
        LinearLayout.LayoutParams lockLp = new LinearLayout.LayoutParams(
            lockSize, lockSize);
        lockLp.leftMargin = UiTheme.dp(act, 4);
        seams.lockBtn.setLayoutParams(lockLp);
        seams.lockIcon = new ImageView(act);
        int glyph = UiTheme.dp(act, UiTheme.ICON_GLYPH);
        seams.lockIcon.setLayoutParams(new LinearLayout.LayoutParams(glyph, glyph));
        ((LinearLayout) seams.lockBtn).addView(seams.lockIcon);
        seams.lockBtn.setOnClickListener(v ->
            PermissionsSheet.show(act, () -> refreshLock(act)));
        bar.addView(seams.lockBtn);

        bar.addView(input, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));

        if (replaced != null && replaced.voice != null
                && replaced.voice.isRecording()) {
            replaced.voice.toggle();
        }
        seams.voice = new VoiceController(act, input,
            new VoiceController.Callbacks() {
                @Override public void onSendRequested() {
                    // The send button's own route: the settled
                    // transcript starts a new chat through the
                    // Host, and the input clears as it goes.
                    String text = input.getText().toString().trim();
                    if (text.isEmpty()) return;
                    input.setText("");
                    host.onComposerSend(text);
                }
                @Override public void onRecordingChanged(
                        boolean recording) {
                    if (seams.micIcon != null) {
                        seams.micIcon.setColorFilter(recording
                            ? UiTheme.COLOR_ACCENT
                            : UiTheme.COLOR_MUTED);
                    }
                }
            });
        View micBtn = iconButton(act, R.drawable.ic_mic,
            UiTheme.COLOR_MUTED, v -> {
                if (seams.voice != null) {
                    seams.voice.toggle();
                }
            });
        if (micBtn instanceof LinearLayout
                && ((LinearLayout) micBtn).getChildCount() > 0
                && ((LinearLayout) micBtn).getChildAt(0)
                    instanceof ImageView) {
            seams.micIcon = (ImageView) ((LinearLayout) micBtn).getChildAt(0);
        }
        bar.addView(micBtn);

        View sendBtn = iconButton(act, R.drawable.ic_arrow_up,
            UiTheme.COLOR_ON_ACCENT, v -> {
                String text = input.getText().toString().trim();
                if (text.isEmpty()) return;
                input.setText("");
                host.onComposerSend(text);
            });
        sendBtn.setBackground(UiTheme.pill(act, UiTheme.COLOR_ACCENT));
        LinearLayout.LayoutParams slp =
            (LinearLayout.LayoutParams) sendBtn.getLayoutParams();
        slp.leftMargin = UiTheme.dp(act, 4);
        sendBtn.setLayoutParams(slp);
        bar.addView(sendBtn);
        return bar;
    }
}
