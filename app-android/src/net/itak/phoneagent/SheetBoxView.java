package net.itak.phoneagent;

import android.content.Context;
import android.graphics.Typeface;
import android.view.View;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.io.File;
import java.io.FileInputStream;
import java.nio.charset.StandardCharsets;
import java.util.List;

/**
 * The spreadsheet box (0.36.139): a sheet in a
 * conversation, shown as a small table of its first
 * rows rather than a file name. The header carries
 * the name, the kind, and the size; the preview reads
 * the file's head and lays out the first rows and
 * columns as a grid (the first row bold, the way a
 * sheet's header row reads), each cell cut to one
 * line. Tapping the box opens the sheet through the
 * system viewer; the doors row carries Open and
 * Share.
 *
 * The preview reads delimited text the phone can
 * parse plainly: CSV and TSV, the sheet forms that
 * flow through chat today (attachments and workspace
 * files). A workbook in a binary format (xlsx) lands
 * in the generic file box instead: no parser for it
 * ships in the app, and a fake table would be a fake
 * road. A sheet that will not read keeps its box with
 * a plain note where the table would be.
 */
public class SheetBoxView {

    /** Preview shape: enough rows and columns to know
     *  what the sheet is, small enough to stay a box. */
    private static final int PREVIEW_ROWS = 6;
    private static final int PREVIEW_COLS = 4;
    /** How much of the file's head the preview reads:
     *  the first rows live there by construction. */
    private static final int READ_CAP_BYTES = 64 * 1024;
    private static final int CELL_PAD_DP = 4;

    private final LinearLayout root;
    private final TextView nameView;

    public SheetBoxView(Context ctx, File file,
            String displayName) {
        root = FileBoxShell.card(ctx);
        String name = displayName == null
            || displayName.isEmpty()
            ? file.getName() : displayName;
        String facts = "Spreadsheet · "
            + FileAttach.humanBytes(file.length());
        nameView = FileBoxShell.header(ctx, root,
            R.drawable.ic_layers, name, facts);

        List<List<String>> rows = readPreview(file);
        if (rows == null || rows.isEmpty()) {
            TextView note = UiTheme.text(ctx,
                UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
            note.setText("No preview for this sheet.");
            note.setLayoutParams(FileBoxShell.previewLp(ctx, 0));
            root.addView(note);
        } else {
            root.addView(table(ctx, rows));
        }
        root.setOnClickListener(v -> FileDoors.open(ctx, file));
        FileBoxShell.doors(ctx, root, file);
    }

    /** The preview grid: one horizontal row per sheet
     *  row, cells sharing the width evenly, the first
     *  row in bold, a hairline between rows. */
    private View table(Context ctx, List<List<String>> rows) {
        LinearLayout grid = new LinearLayout(ctx);
        grid.setOrientation(LinearLayout.VERTICAL);
        grid.setLayoutParams(FileBoxShell.previewLp(ctx, 0));
        for (int r = 0; r < rows.size(); r++) {
            if (r > 0) {
                View line = new View(ctx);
                line.setBackgroundColor(UiTheme.COLOR_EDGE);
                line.setLayoutParams(
                    new LinearLayout.LayoutParams(
                        LinearLayout.LayoutParams.MATCH_PARENT,
                        1));
                grid.addView(line);
            }
            LinearLayout rowView = new LinearLayout(ctx);
            rowView.setOrientation(LinearLayout.HORIZONTAL);
            List<String> cells = rows.get(r);
            for (int c = 0; c < cells.size(); c++) {
                TextView cell = UiTheme.text(ctx,
                    UiTheme.TEXT_CHIP, UiTheme.COLOR_TEXT,
                    r == 0);
                cell.setText(cells.get(c));
                cell.setSingleLine(true);
                cell.setEllipsize(
                    android.text.TextUtils.TruncateAt.END);
                int p = UiTheme.dp(ctx, CELL_PAD_DP);
                cell.setPadding(p, p, p, p);
                cell.setLayoutParams(
                    new LinearLayout.LayoutParams(0,
                        LinearLayout.LayoutParams.WRAP_CONTENT,
                        1f));
                if (r == 0) {
                    cell.setTypeface(null, Typeface.BOLD);
                }
                rowView.addView(cell);
            }
            grid.addView(rowView);
        }
        return grid;
    }

    /** Reads the file's head and parses the preview
     *  rows; null when the file will not read, with the
     *  reason in diag. */
    private List<List<String>> readPreview(File file) {
        try {
            FileInputStream in = new FileInputStream(file);
            try {
                byte[] buf = new byte[READ_CAP_BYTES];
                int total = 0;
                int got;
                while (total < buf.length
                        && (got = in.read(buf, total,
                            buf.length - total)) > 0) {
                    total += got;
                }
                String text = new String(buf, 0, total,
                    StandardCharsets.UTF_8);
                int nl = text.indexOf('\n');
                String firstLine = nl >= 0
                    ? text.substring(0, nl) : text;
                char delim = ContentBoxes.delimiterFor(
                    file.getName(), firstLine);
                return ContentBoxes.sheetPreview(text,
                    PREVIEW_ROWS, PREVIEW_COLS, delim);
            } finally {
                in.close();
            }
        } catch (Exception e) {
            Core.nativeDiag("sheet box: preview failed for "
                + file.getPath() + ": " + e);
            return null;
        }
    }

    public View view() {
        return root;
    }

    /** The name view, so find-in-chat can read it. */
    public TextView nameView() {
        return nameView;
    }
}
