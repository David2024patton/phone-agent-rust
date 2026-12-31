package net.itak.phoneagent;

import android.app.Activity;
import android.content.Intent;
import android.view.Gravity;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.util.ArrayList;
import java.util.List;

/**
 * The bottom navigation bar (0.36.116, David's feature):
 * one shared module carrying the app's primary sections
 * under the chat, in the shape of the bar David circled in
 * his Muse app screenshot. Every screen the bar appears
 * on attaches this same component; there are no per-screen
 * copies.
 *
 * Sections and their real surfaces (0.36.130, David's
 * order: no Chats stop, a Crews stop added; 0.36.134:
 * every surface is a destination module in the one
 * static frame, AppShell, hosted by HomeActivity):
 * - Assistant: the home destination, mode Assistant.
 * - Code: the home destination, mode Code.
 * - Pros: the Pros module in the frame's socket.
 * - Crews: the Crews module in the frame's socket.
 * - Settings: the Settings module in the frame's socket.
 * The standalone PalsActivity, CrewsActivity, and
 * SettingsActivity remain as thin wrappers hosting the
 * same modules for callers that open them directly;
 * the bar itself never routes to them any more.
 *
 * The tap decisions and the section order are the pure
 * BottomNavPolicy's, pinned by its standalone suite;
 * this class is the Android half that carries them out.
 *
 * The bar is always a sibling in the host's layout, never
 * an overlay: hosts give their content the space above it,
 * so it never covers a composer or any input, and it sits
 * above the system navigation.
 *
 * One bar, never moving (0.36.131, David's law): this
 * class is the only bottom bar in the app, and every
 * host attaches it the same way, as the last child of
 * an unpadded vertical shell whose content takes the
 * weighted space above it. No host padding, inset, or
 * local copy: the bar's bounds, height, order, icons,
 * and labels are then identical on home, conversation,
 * Pros, Crews, and Settings, and a tap changes only the
 * content above the bar and the bar's active mark. The
 * one host found breaking the shape was MainActivity,
 * which added the bar inside its padded content column
 * and so rendered it inset and floated; 0.36.131 moved
 * it into the shared shell shape. A new host that wants
 * the bar follows the shell shape or does not get one. Navigation never finishes
 * the current activity, so unsent composer input and any
 * in-flight chat state survive a section switch: the chat
 * activity stays on the stack under the section opened,
 * and Back returns to it with its input intact.
 *
 * One host switches in place instead of navigating
 * (0.36.131): MainActivity sets a ModeTapHandler, so a
 * tap on the other mode's stop flips the open
 * conversation's own mode where it stands, with its
 * thread, scroll, and composer untouched. See
 * ModeTapHandler.
 *
 * Icons are the app's existing drawn set (the same PNG
 * glyphs the home segment and doors use); no emoji.
 * Telemetry is Beacon names and counts only: one pulse
 * per tap, one diag line per navigation, no content.
 */
public final class BottomNav {

    /** The bar's sections, in bar order. The label and the
     *  drawn icon for each section live here, in one named
     *  table, so no layout code buries them. */
    public enum Section {
        ASSISTANT("Assistant", R.drawable.ic_chat),
        CODE("Code", R.drawable.ic_code),
        PROS("Pros", R.drawable.ic_person),
        CREWS("Crews", R.drawable.ic_nodes),
        SETTINGS("Settings", R.drawable.ic_gear);

        final String label;
        final int iconRes;

        Section(String label, int iconRes) {
            this.label = label;
            this.iconRes = iconRes;
        }
    }

    // Bar geometry, in dp, named here rather than buried
    // in layout calls.
    private static final int ICON_DP = 22;
    private static final int CELL_PAD_V_DP = 6;
    private static final int CELL_MARGIN_H_DP = 4;
    private static final int CELL_RADIUS_DP = 12;
    private static final int DIVIDER_DP = 1;

    /** A host that can switch its own mode in place
     *  (0.36.131: MainActivity switching the open
     *  conversation between Assistant and Code). When a
     *  host sets a handler, a tap that BottomNavPolicy
     *  decides is GO_HOME is offered to it first; the
     *  handler answering true consumes the tap and the
     *  bar moves its mark to the tapped section. A host
     *  that sets no handler keeps the plain go-home
     *  navigation exactly as before. */
    public interface ModeTapHandler {
        /** True when the host took the mode tap itself. */
        boolean onModeTap(boolean codeMode);
    }

    private ModeTapHandler modeTapHandler;

    /** Set (or clear, with null) the in-place mode tap
     *  handler. See ModeTapHandler. */
    public void setModeTapHandler(ModeTapHandler handler) {
        modeTapHandler = handler;
    }

    /** A host that owns every tap itself (0.36.134:
     *  AppShell, the static frame). When a host sets a
     *  section tap handler, every tap is offered to it
     *  first, before any navigation decision here; the
     *  handler answering true consumes the tap and owns
     *  the active mark (through setActive), and a false
     *  answer falls through to the plain navigation below.
     *  The shell answers true always: inside the frame a
     *  tap is a socket swap, never a new window. */
    public interface SectionTapHandler {
        /** True when the host took the tap itself. */
        boolean onSectionTap(Section section);
    }

    private SectionTapHandler sectionTapHandler;

    /** Set (or clear, with null) the whole-tap handler.
     *  See SectionTapHandler. */
    public void setSectionTapHandler(SectionTapHandler handler) {
        sectionTapHandler = handler;
    }

    private final Activity act;
    private final LinearLayout bar;
    private final List<LinearLayout> cells = new ArrayList<>();
    private final List<ImageView> icons = new ArrayList<>();
    private final List<TextView> labels = new ArrayList<>();
    private Section active;

    private BottomNav(Activity act, Section active) {
        this.act = act;
        this.active = active;
        bar = new LinearLayout(act);
        bar.setOrientation(LinearLayout.VERTICAL);
        bar.setBackgroundColor(UiTheme.COLOR_BG);

        View divider = new View(act);
        divider.setBackgroundColor(UiTheme.COLOR_EDGE);
        bar.addView(divider, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            UiTheme.dp(act, DIVIDER_DP)));

        LinearLayout row = new LinearLayout(act);
        row.setOrientation(LinearLayout.HORIZONTAL);
        bar.addView(row, new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT));

        for (Section s : Section.values()) {
            row.addView(buildCell(s));
        }
        restyle();
    }

    /** Build the bar for a host activity, marking the
     *  section the host belongs to. The host adds view()
     *  as the last child of a vertical layout so the bar
     *  takes its own space at the bottom. */
    public static BottomNav attach(Activity act, Section active) {
        return new BottomNav(act, active);
    }

    public View view() { return bar; }

    /** The section currently marked active. */
    public Section active() { return active; }

    /** Move the active mark (a host whose section changes
     *  in place, like HomeActivity's mode segment, calls
     *  this so the bar and the screen never disagree). */
    public void setActive(Section section) {
        if (section == active) return;
        active = section;
        restyle();
    }

    private LinearLayout buildCell(final Section section) {
        LinearLayout cell = new LinearLayout(act);
        cell.setOrientation(LinearLayout.VERTICAL);
        cell.setGravity(Gravity.CENTER);
        int padV = UiTheme.dp(act, CELL_PAD_V_DP);
        cell.setPadding(0, padV, 0, padV);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        lp.leftMargin = UiTheme.dp(act, CELL_MARGIN_H_DP);
        lp.rightMargin = UiTheme.dp(act, CELL_MARGIN_H_DP);
        lp.topMargin = UiTheme.dp(act, CELL_MARGIN_H_DP);
        lp.bottomMargin = UiTheme.dp(act, CELL_MARGIN_H_DP);
        cell.setLayoutParams(lp);
        cell.setContentDescription(section.label);
        cell.setClickable(true);

        ImageView icon = UiTheme.iconView(act, section.iconRes,
            ICON_DP, UiTheme.COLOR_MUTED);
        // iconView returns a fixed-size view; center it in
        // the vertical cell.
        LinearLayout.LayoutParams ilp = new LinearLayout.LayoutParams(
            UiTheme.dp(act, ICON_DP), UiTheme.dp(act, ICON_DP));
        ilp.gravity = Gravity.CENTER_HORIZONTAL;
        icon.setLayoutParams(ilp);
        cell.addView(icon);
        icons.add(icon);

        TextView label = UiTheme.text(act, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        label.setText(section.label);
        LinearLayout.LayoutParams tlp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.WRAP_CONTENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        tlp.gravity = Gravity.CENTER_HORIZONTAL;
        label.setLayoutParams(tlp);
        cell.addView(label);
        labels.add(label);

        cells.add(cell);
        cell.setOnClickListener(v -> onTap(section));
        return cell;
    }

    private void restyle() {
        Section[] order = Section.values();
        for (int i = 0; i < order.length; i++) {
            boolean on = order[i] == active;
            int tint = on ? UiTheme.COLOR_TEXT : UiTheme.COLOR_MUTED;
            cells.get(i).setBackground(on
                ? UiTheme.rounded(act, UiTheme.COLOR_SEG_SELECTED,
                    CELL_RADIUS_DP)
                : null);
            icons.get(i).setColorFilter(tint);
            labels.get(i).setTextColor(tint);
            labels.get(i).setTypeface(null,
                on ? android.graphics.Typeface.BOLD
                   : android.graphics.Typeface.NORMAL);
        }
    }

    private void onTap(Section section) {
        Core.nativePulse("bottom_nav_tap");
        Core.nativeDiag("bottom nav: tap " + section.label
            + " from " + act.getClass().getSimpleName());
        // The static frame (0.36.134) gets every tap first;
        // its yes consumes the tap whole.
        if (sectionTapHandler != null
                && sectionTapHandler.onSectionTap(section)) {
            return;
        }
        BottomNavPolicy.Decision decision = BottomNavPolicy.decide(
            section.name(), active.name());
        switch (decision) {
            case NONE:
                return;
            case GO_HOME:
                // A host that switches mode in place
                // (0.36.131) gets the tap first; its yes
                // consumes the tap and the mark moves
                // here, so the bar and the host's mode
                // never disagree.
                if (modeTapHandler != null
                        && modeTapHandler.onModeTap(
                            section == Section.CODE)) {
                    setActive(section);
                    return;
                }
                goHome(section, section == Section.CODE
                    ? UiSettings.MODE_CODE : UiSettings.MODE_CHAT);
                return;
            case OPEN_ACTIVITY:
                openSection(section);
                return;
        }
    }

    /** Open a section whose destination lives in the
     *  static frame (0.36.134). Every primary destination
     *  is a module in AppShell's socket now, hosted by
     *  HomeActivity, so a tap from any screen outside the
     *  frame (the conversation, a standalone destination
     *  wrapper) routes to the frame with the section
     *  named: HomeActivity is singleTop, so the standing
     *  shell takes the section in onNewIntent and swaps
     *  its socket in place, and a cold route builds the
     *  one shell with that section showing. Nothing is
     *  finished, so a chat left behind keeps its state. */
    private void openSection(Section section) {
        if (act instanceof HomeActivity) {
            ((HomeActivity) act).bottomNavGoSection(section.name());
            return;
        }
        Intent i = new Intent(act, HomeActivity.class);
        i.putExtra(HomeActivity.EXTRA_NAV_SECTION, section.name());
        act.startActivity(i);
    }

    /**
     * Land on the home surface for a section. When the host
     * already is HomeActivity the switch happens in place.
     * Otherwise a plain startActivity pushes HomeActivity
     * over the current activity: nothing is finished, so a
     * chat left behind keeps its unsent composer text and
     * its run state, and Back returns to it untouched.
     */
    private void goHome(Section section, int mode) {
        if (act instanceof HomeActivity) {
            ((HomeActivity) act).bottomNavGoMode(mode);
            return;
        }
        Intent i = new Intent(act, HomeActivity.class);
        i.putExtra(HomeActivity.EXTRA_NAV_SECTION, section.name());
        i.putExtra(HomeActivity.EXTRA_NAV_MODE, mode);
        act.startActivity(i);
    }
}
