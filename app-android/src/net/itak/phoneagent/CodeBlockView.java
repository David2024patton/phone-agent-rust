package net.itak.phoneagent;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.graphics.Typeface;
import android.view.Gravity;
import android.view.MotionEvent;
import android.view.View;
import android.widget.HorizontalScrollView;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

/**
 * The code box (0.36.139): one fenced code block inside
 * a reply, in its own bordered card, never raw text in
 * the chat. The header carries the fence language, a
 * Copy control, and an expand arrow. The code sits in
 * the box's own scroll area: collapsed, the area shows
 * the first stretch of code (PREVIEW_H_DP tall) and
 * scrolls inside the box, both ways; the arrow expands
 * the area to the whole block (up to EXPANDED_MAX_H_DP,
 * still scrolling inside the box past that) and
 * collapses it back. Long lines scroll sideways rather
 * than wrapping, so code keeps its shape.
 *
 * While a reply is still streaming, the box is built
 * open: the header shows a Writing note and setCode
 * grows the content in place, so code arrives inside
 * its box from the first line on.
 *
 * The code text view always holds the whole block, so
 * find-in-chat reads all of it, preview or not. Sizes
 * and colors come from UiTheme; the layout numbers
 * specific to this box are named constants here,
 * matching how this card has always named its own.
 */
public class CodeBlockView {

    private static final int PAD_DP = 12;
    private static final int HEADER_TO_CODE_GAP_DP = 8;
    private static final int COPY_BOX_DP = 32;
    private static final int COPY_GLYPH_DP = 16;
    /** Collapsed code area height: about eight lines of
     *  code text, the "shows a little code" stretch. */
    private static final int PREVIEW_H_DP = 168;
    /** Expanded code area ceiling: past this the box
     *  keeps scrolling internally rather than pushing
     *  the whole conversation down the screen. */
    private static final int EXPANDED_MAX_H_DP = 480;

    private final Context ctx;
    private final LinearLayout root;
    private final ScrollView codeScroll;
    private final TextView codeText;
    private final TextView stateLabel;
    private final ImageView expandIcon;
    private String code;
    private boolean expanded;

    public CodeBlockView(Context ctx, String language,
            final String code) {
        this(ctx, language, code, false);
    }

    public CodeBlockView(Context ctx, String language,
            final String code, boolean open) {
        this.ctx = ctx;
        this.code = code == null ? "" : code;
        root = new LinearLayout(ctx);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackground(UiTheme.roundedEdge(ctx,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_CARD, false));
        int pad = UiTheme.dp(ctx, PAD_DP);
        root.setPadding(pad, pad, pad, pad);

        LinearLayout header = new LinearLayout(ctx);
        header.setOrientation(LinearLayout.HORIZONTAL);
        header.setGravity(Gravity.CENTER_VERTICAL);
        TextView lang = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        lang.setText(language == null || language.isEmpty()
            ? ReplySegments.DEFAULT_LANGUAGE : language);
        lang.setLayoutParams(new LinearLayout.LayoutParams(0,
            LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
        header.addView(lang);

        stateLabel = UiTheme.text(ctx, UiTheme.TEXT_CHIP,
            UiTheme.COLOR_MUTED, false);
        stateLabel.setText(open ? "Writing" : "");
        LinearLayout.LayoutParams slp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.WRAP_CONTENT,
                LinearLayout.LayoutParams.WRAP_CONTENT);
        slp.rightMargin = UiTheme.dp(ctx, 8);
        stateLabel.setLayoutParams(slp);
        header.addView(stateLabel);

        header.addView(headerButton(R.drawable.ic_copy,
            "Copy code", v -> {
                ClipboardManager cm = (ClipboardManager)
                    ctx.getSystemService(
                        Context.CLIPBOARD_SERVICE);
                if (cm != null) {
                    cm.setPrimaryClip(ClipData.newPlainText(
                        "code block", this.code));
                }
                Toast.makeText(ctx, "Copied",
                    Toast.LENGTH_SHORT).show();
            }));

        expandIcon = UiTheme.iconView(ctx,
            R.drawable.ic_chev_down, COPY_GLYPH_DP,
            UiTheme.COLOR_MUTED);
        LinearLayout expandBox = new LinearLayout(ctx);
        expandBox.setGravity(Gravity.CENTER);
        int boxSize = UiTheme.dp(ctx, COPY_BOX_DP);
        expandBox.setLayoutParams(
            new LinearLayout.LayoutParams(boxSize, boxSize));
        expandBox.addView(expandIcon);
        expandBox.setContentDescription("Show all the code");
        expandBox.setOnClickListener(v -> setExpanded(!expanded));
        header.addView(expandBox);
        root.addView(header);

        codeText = UiTheme.text(ctx, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        codeText.setTypeface(Typeface.MONOSPACE);
        codeText.setText(this.code);
        // One long line keeps its shape: no wrapping, the
        // horizontal scroller below carries it sideways.
        codeText.setHorizontallyScrolling(true);

        HorizontalScrollView hScroll =
            new HorizontalScrollView(ctx);
        hScroll.addView(codeText);
        codeScroll = new ScrollView(ctx);
        codeScroll.addView(hScroll);
        LinearLayout.LayoutParams clp =
            new LinearLayout.LayoutParams(
                LinearLayout.LayoutParams.MATCH_PARENT,
                UiTheme.dp(ctx, PREVIEW_H_DP));
        clp.topMargin = UiTheme.dp(ctx, HEADER_TO_CODE_GAP_DP);
        codeScroll.setLayoutParams(clp);
        // The box's scroll is its own: a drag that starts
        // on the code scrolls the code, not the chat.
        codeScroll.setOnTouchListener((v, ev) -> {
            if (ev.getAction() == MotionEvent.ACTION_DOWN
                    || ev.getAction()
                        == MotionEvent.ACTION_MOVE) {
                v.getParent()
                    .requestDisallowInterceptTouchEvent(true);
            }
            return false;
        });
        root.addView(codeScroll);
    }

    private View headerButton(int resId, String description,
            View.OnClickListener click) {
        LinearLayout box = new LinearLayout(ctx);
        box.setGravity(Gravity.CENTER);
        int boxSize = UiTheme.dp(ctx, COPY_BOX_DP);
        box.setLayoutParams(
            new LinearLayout.LayoutParams(boxSize, boxSize));
        box.addView(UiTheme.iconView(ctx, resId,
            COPY_GLYPH_DP, UiTheme.COLOR_MUTED));
        box.setContentDescription(description);
        box.setOnClickListener(click);
        return box;
    }

    /** Grows or replaces the block's code, the streaming
     *  road: the header's Writing note follows the open
     *  flag, and the expanded state survives updates. */
    public void setCode(String newCode, boolean open) {
        code = newCode == null ? "" : newCode;
        codeText.setText(code);
        stateLabel.setText(open ? "Writing" : "");
        if (expanded) applyExpandedHeight();
    }

    /** The expand arrow's work, both ways. */
    public void setExpanded(boolean want) {
        expanded = want;
        expandIcon.setImageResource(expanded
            ? R.drawable.ic_chev_up : R.drawable.ic_chev_down);
        expandIcon.setContentDescription(expanded
            ? "Show less code" : "Show all the code");
        if (expanded) {
            applyExpandedHeight();
        } else {
            LinearLayout.LayoutParams lp =
                (LinearLayout.LayoutParams)
                    codeScroll.getLayoutParams();
            lp.height = UiTheme.dp(ctx, PREVIEW_H_DP);
            codeScroll.setLayoutParams(lp);
        }
    }

    public boolean isExpanded() {
        return expanded;
    }

    /** Sizes the code area to the whole block, capped:
     *  measured after layout, when the text knows its
     *  own height. */
    private void applyExpandedHeight() {
        codeScroll.post(() -> {
            if (!expanded) return;
            int content = codeText.getHeight();
            int cap = UiTheme.dp(ctx, EXPANDED_MAX_H_DP);
            int h = content <= 0 ? cap
                : Math.min(content, cap);
            LinearLayout.LayoutParams lp =
                (LinearLayout.LayoutParams)
                    codeScroll.getLayoutParams();
            if (lp.height != h) {
                lp.height = h;
                codeScroll.setLayoutParams(lp);
            }
        });
    }

    public View view() {
        return root;
    }

    /** The monospace code text view, so find-in-chat can read it. */
    public TextView codeView() {
        return codeText;
    }
}
