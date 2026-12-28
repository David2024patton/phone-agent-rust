package net.itak.phoneagent;

import android.content.Context;
import android.view.Gravity;
import android.view.View;
import android.widget.Button;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.PopupMenu;
import android.widget.TextView;

import java.util.Locale;

/**
 * One model card for the chooser, in the reference's vertical
 * shape: the real model name as the title with a per-card overflow
 * button at the top right, the tier word as a secondary label, the
 * size line in the reference format ("533 MB \u00B7 GGUF"), one
 * description line that says what the model is good for and where
 * it is limited (the typing-speed fact folded in, not a separate
 * line), the fit verdict on its own line, and for the recommended
 * card a badge pill on its own line plus the sentence that
 * explains the pick. The card ends with a filled Download button;
 * while a download runs the button slot itself carries the numeric
 * percent, and a stopped download says so on the card. Downloaded
 * and current state are shown on the card instead of offering a
 * fresh download. A too-big tier stays full opacity: its action
 * slot carries the plain reason it cannot be downloaded instead
 * of a silently dead, faded card.
 *
 * The fit verdicts and the recommended flag come from the Rust
 * core through ModelEntry; this class only renders them and owns
 * the display labels. The recommended flag is speed-first on
 * purpose (the fastest tier that still fits comfortably), so the
 * badge word stays "Recommended" and the sentence describes speed
 * and fit, never "best quality" or "largest model".
 */
public class TierCard {

    /** Actions the card can ask its host to run for its entry. */
    public interface ActionListener {
        void onDownload(ModelEntry e);
        void onUseCurrent(ModelEntry e);
        void onDelete(ModelEntry e);
        void onLimits(ModelEntry e);
    }

    private final Context ctx;
    private final ModelEntry entry;
    private final LinearLayout root;
    private final Button actionButton;
    private final TextView actionNote;
    /** The pair state line for a paired entry: the senses when
     *  the pair is whole, or the missing-companion note when the
     *  main file is on the phone without it. Null for unpaired. */
    private final TextView pairNote;
    private ActionListener listener;
    private boolean downloaded = false;
    private boolean current = false;

    /** Display label for a Rust fit verdict. */
    public static String fitLabel(ModelEntry e) {
        if ("comfort".equals(e.fit)) return "Fits this phone well";
        if ("tight".equals(e.fit)) return "Tight on this phone, may run slow";
        return "Too big for this phone";
    }

    /** A tier the phone cannot run offers no download. */
    public static boolean fits(ModelEntry e) {
        return !"toobig".equals(e.fit);
    }

    /**
     * The model's real name, from the stable catalog id the Rust
     * core assigns (the catalog URLs and file names carry the same
     * names). Falls back to the tier title for an unknown id.
     */
    public static String modelName(ModelEntry e) {
        if ("light".equals(e.id)) return "Qwen 3.5 0.8B";
        if ("balanced".equals(e.id)) return "Qwen 3.5 2B";
        if ("powerful".equals(e.id)) return "Qwen 3.5 4B";
        return e.title;
    }

    /** Size line in the reference format: MB under a gigabyte, then the format. */
    public static String sizeLine(ModelEntry e) {
        if (e.bytes < 1_000_000_000L) {
            return Math.round(e.bytes / 1_000_000.0) + " MB \u00B7 GGUF";
        }
        return String.format(Locale.US, "%.2f", e.bytes / 1_000_000_000.0) + " GB \u00B7 GGUF";
    }

    /**
     * One description slot per tier: what it is good for, its
     * typing-speed fact, and its honest limit, in plain sentences
     * built from the catalog's own blurb and speed line.
     */
    public static String description(ModelEntry e) {
        if ("light".equals(e.id)) {
            return e.blurb + " " + e.speedLine
                + ". Best for simple chat; limited room for long or hard questions.";
        }
        if ("balanced".equals(e.id)) {
            return e.blurb + " " + e.speedLine
                + ", so answers take longer to arrive.";
        }
        if ("powerful".equals(e.id)) {
            return e.blurb + " " + e.speedLine
                + ", and it needs the most memory of the three.";
        }
        return e.blurb + " " + e.speedLine + ".";
    }

    /** Why the badged card is the pick, in our speed-first terms. */
    public static String recommendedSentence() {
        return "Our pick for this phone: the fastest typing that still "
            + "fits comfortably in its memory.";
    }

    public TierCard(Context ctx, ModelEntry entry) {
        this.ctx = ctx;
        this.entry = entry;

        root = new LinearLayout(ctx);
        root.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(ctx, UiTheme.PAD_CARD);
        root.setPadding(pad, pad, pad, pad);
        root.setBackground(UiTheme.roundedEdge(ctx, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_CARD, entry.recommended));
        LinearLayout.LayoutParams rootLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        rootLp.setMargins(0, UiTheme.dp(ctx, 6), 0, UiTheme.dp(ctx, 6));
        root.setLayoutParams(rootLp);

        // Title row: real model name, overflow button top right.
        LinearLayout titleRow = new LinearLayout(ctx);
        titleRow.setOrientation(LinearLayout.HORIZONTAL);
        titleRow.setGravity(Gravity.CENTER_VERTICAL);
        TextView title = UiTheme.text(ctx, UiTheme.TEXT_TITLE, UiTheme.COLOR_TEXT, true);
        title.setText(modelName(entry));
        titleRow.addView(title, new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        ImageView overflow = UiTheme.iconView(ctx, R.drawable.ic_dots_v,
            UiTheme.ICON_GLYPH, UiTheme.COLOR_MUTED);
        overflow.setContentDescription("Options for " + modelName(entry));
        int ovPad = UiTheme.dp(ctx, 6);
        overflow.setPadding(ovPad, ovPad, ovPad, ovPad);
        overflow.setOnClickListener(v -> showOverflow(overflow));
        titleRow.addView(overflow);
        root.addView(titleRow);

        // Tier word as the secondary label under the real name.
        // A library-only paired entry is not a tier: its label
        // names what it is instead.
        TextView tier = UiTheme.text(ctx, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        tier.setText(entry.hasCompanion()
            ? "Multimodal pair" : entry.title + " tier");
        root.addView(tier);

        TextView size = UiTheme.text(ctx, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
        size.setText(sizeLine(entry));
        root.addView(size);

        // A paired entry shows both sizes honestly: the main
        // file line above, then the companion line and the
        // senses the pair brings, in plain words.
        if (entry.hasCompanion()) {
            TextView comp = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            comp.setText("Vision and audio file: "
                + entry.companionSizeText() + " \u00B7 GGUF");
            root.addView(comp);
            if (!entry.senses.isEmpty()) {
                TextView senses = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                    UiTheme.COLOR_MUTED, false);
                senses.setText(entry.senses);
                root.addView(senses);
            }
            pairNote = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_WARNING, false);
            pairNote.setPadding(0, UiTheme.dp(ctx, 6), 0, 0);
            pairNote.setVisibility(View.GONE);
            root.addView(pairNote);
        } else {
            pairNote = null;
        }

        TextView desc = UiTheme.text(ctx, UiTheme.TEXT_NOTE, UiTheme.COLOR_MUTED, false);
        desc.setText(description(entry));
        desc.setPadding(0, UiTheme.dp(ctx, 6), 0, 0);
        root.addView(desc);

        if (fits(entry)) {
            TextView fit = UiTheme.text(ctx, UiTheme.TEXT_SMALL,
                entry.recommended ? UiTheme.COLOR_ACCENT : UiTheme.COLOR_MUTED, false);
            fit.setText(fitLabel(entry));
            fit.setPadding(0, UiTheme.dp(ctx, 6), 0, 0);
            root.addView(fit);
        }

        if (entry.recommended) {
            LinearLayout badgeRow = new LinearLayout(ctx);
            badgeRow.setOrientation(LinearLayout.HORIZONTAL);
            badgeRow.setPadding(0, UiTheme.dp(ctx, 8), 0, 0);
            badgeRow.addView(UiTheme.badge(ctx, "Recommended"));
            root.addView(badgeRow);
            TextView why = UiTheme.text(ctx, UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
            why.setText(recommendedSentence());
            why.setPadding(0, UiTheme.dp(ctx, 6), 0, 0);
            root.addView(why);
        }

        // Action slot: filled Download button, or the state that
        // replaces it (downloaded, current, or the too-big reason).
        actionButton = UiTheme.primaryButton(ctx, "Download");
        LinearLayout.LayoutParams btnLp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        btnLp.setMargins(0, UiTheme.dp(ctx, 10), 0, 0);
        actionButton.setLayoutParams(btnLp);
        actionButton.setOnClickListener(v -> {
            if (listener != null) listener.onDownload(entry);
        });
        root.addView(actionButton);

        actionNote = UiTheme.text(ctx, UiTheme.TEXT_SMALL, UiTheme.COLOR_WARNING, false);
        actionNote.setPadding(0, UiTheme.dp(ctx, 10), 0, 0);
        actionNote.setVisibility(View.GONE);
        root.addView(actionNote);

        refreshActionSlot();
    }

    private void showOverflow(View anchor) {
        PopupMenu menu = new PopupMenu(ctx, anchor);
        if (!downloaded && fits(entry)) menu.getMenu().add("Download");
        if (downloaded && !current) menu.getMenu().add("Use this model");
        if (downloaded) menu.getMenu().add("Model settings");
        if (downloaded) menu.getMenu().add("Delete model");
        if (menu.getMenu().size() == 0) menu.getMenu().add("No actions yet");
        menu.setOnMenuItemClickListener(item -> {
            if (listener == null) return true;
            String t = String.valueOf(item.getTitle());
            if ("Download".equals(t)) listener.onDownload(entry);
            else if ("Use this model".equals(t)) listener.onUseCurrent(entry);
            else if ("Model settings".equals(t)) listener.onLimits(entry);
            else if ("Delete model".equals(t)) listener.onDelete(entry);
            return true;
        });
        menu.show();
    }

    private void refreshActionSlot() {
        if (!fits(entry)) {
            actionButton.setVisibility(View.GONE);
            actionNote.setText("Too big for this phone: it needs more memory "
                + "than this phone has, so it cannot be downloaded here.");
            actionNote.setVisibility(View.VISIBLE);
            return;
        }
        actionNote.setVisibility(View.GONE);
        actionButton.setVisibility(View.VISIBLE);
        if (downloaded) {
            actionButton.setText(current ? "On this phone - Current" : "On this phone");
            actionButton.setEnabled(false);
        } else {
            actionButton.setText("Download");
            actionButton.setEnabled(true);
        }
    }

    public void setActionListener(ActionListener listener) {
        this.listener = listener;
    }

    /** Downloaded and current state, from the host's on-disk check. */
    public void setOwnedState(boolean downloaded, boolean current) {
        this.downloaded = downloaded;
        this.current = current;
        if (pairNote != null) {
            // The main file without its companion: the model
            // runs text only, and the card says the senses are
            // missing until the companion arrives.
            boolean missing = ModelCatalog.isCompanionMissing(ctx, entry);
            pairNote.setText("Vision and audio file missing: this model"
                + " runs text only until it arrives.");
            pairNote.setVisibility(missing ? View.VISIBLE : View.GONE);
        }
        refreshActionSlot();
    }

    public boolean isDownloaded() {
        return downloaded;
    }

    public View view() {
        return root;
    }

    public ModelEntry entry() {
        return entry;
    }

    /** Download starting: accent outline, percent on the button slot. */
    public void setDownloading() {
        root.setBackground(UiTheme.roundedEdge(ctx, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_CARD, true));
        actionNote.setVisibility(View.GONE);
        actionButton.setVisibility(View.VISIBLE);
        actionButton.setText("Downloading 0%");
        actionButton.setEnabled(false);
    }

    public void setPercent(int pct) {
        actionButton.setText("Downloading " + pct + "%");
    }

    /** Download stopped: the card says so and the button resumes it. */
    public void setStopped() {
        actionButton.setVisibility(View.VISIBLE);
        actionButton.setText("Stopped - tap to resume");
        actionButton.setEnabled(true);
    }
}
