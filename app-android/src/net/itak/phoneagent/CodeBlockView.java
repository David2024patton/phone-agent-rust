package net.itak.phoneagent;

import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.graphics.Typeface;
import android.view.Gravity;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;
import android.widget.Toast;

/**
 * One fenced code block inside an assistant reply, in the
 * reference shape: a bordered card with a small header row (the
 * fence language word on the left, a Copy code control on the
 * right) and the code itself in monospace underneath. The copy
 * control copies exactly this block's text, nothing else.
 *
 * Sizes and colors come from UiTheme; the few layout numbers
 * specific to this card are named constants here, matching how
 * ChatLog names its own pill numbers.
 */
public class CodeBlockView {

    private static final int PAD_DP = 12;
    private static final int HEADER_TO_CODE_GAP_DP = 8;
    private static final int COPY_BOX_DP = 32;
    private static final int COPY_GLYPH_DP = 16;

    private final LinearLayout root;
    private final TextView codeText;

    public CodeBlockView(Context ctx, String language, final String code) {
        root = new LinearLayout(ctx);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackground(UiTheme.roundedEdge(ctx, UiTheme.COLOR_SURFACE,
            UiTheme.COLOR_EDGE, UiTheme.RADIUS_CARD, false));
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

        LinearLayout copyBox = new LinearLayout(ctx);
        copyBox.setGravity(Gravity.CENTER);
        int boxSize = UiTheme.dp(ctx, COPY_BOX_DP);
        copyBox.setLayoutParams(new LinearLayout.LayoutParams(boxSize, boxSize));
        copyBox.addView(UiTheme.iconView(ctx, R.drawable.ic_copy,
            COPY_GLYPH_DP, UiTheme.COLOR_MUTED));
        copyBox.setContentDescription("Copy code");
        copyBox.setOnClickListener(v -> {
            ClipboardManager cm = (ClipboardManager)
                ctx.getSystemService(Context.CLIPBOARD_SERVICE);
            if (cm != null) {
                cm.setPrimaryClip(ClipData.newPlainText(
                    "code block", code == null ? "" : code));
            }
            Toast.makeText(ctx, "Copied", Toast.LENGTH_SHORT).show();
        });
        header.addView(copyBox);
        root.addView(header);

        codeText = UiTheme.text(ctx, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_TEXT, false);
        codeText.setTypeface(Typeface.MONOSPACE);
        codeText.setText(code == null ? "" : code);
        LinearLayout.LayoutParams clp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        clp.topMargin = UiTheme.dp(ctx, HEADER_TO_CODE_GAP_DP);
        codeText.setLayoutParams(clp);
        root.addView(codeText);
    }

    public View view() {
        return root;
    }

    /** The monospace code text view, so find-in-chat can read it. */
    public TextView codeView() {
        return codeText;
    }
}
