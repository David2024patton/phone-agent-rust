package net.itak.phoneagent;

import android.content.Context;
import android.graphics.Bitmap;
import android.graphics.pdf.PdfRenderer;
import android.os.ParcelFileDescriptor;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.io.File;

/**
 * The PDF box (0.36.139): a PDF in a conversation,
 * shown as a document, not a file name. The header
 * carries the name and the facts the platform gives
 * cheaply: the page count and the size. Under it, the
 * first page rendered as a picture (the platform's own
 * PdfRenderer), so the document reads at a glance.
 * Tapping the box opens the PDF through the system
 * viewer (FileDoors), and the doors row carries Open
 * and Share.
 *
 * Its roads today are the two that carry real PDF
 * files: a PDF the user attached (a copy sits in the
 * chat-media folder) and a PDF a run produced and its
 * reply named (the workspace road). A PDF that will
 * not open for rendering keeps its box and its doors;
 * only the page count and preview go missing, with
 * the reason in diag.
 */
public class PdfBoxView {

    /** First-page picture height ceiling: a portrait
     *  page reads at this size without taking the
     *  whole screen. */
    private static final int PAGE_H_DP = 220;
    /** Render width for the first page, in pixels:
     *  wide enough to read a headline, cheap to make. */
    private static final int RENDER_W_PX = 720;

    private final LinearLayout root;
    private final TextView nameView;

    public PdfBoxView(Context ctx, File file,
            String displayName) {
        root = FileBoxShell.card(ctx);
        String name = displayName == null
            || displayName.isEmpty()
            ? file.getName() : displayName;
        PageFacts facts = readFacts(file);
        StringBuilder line = new StringBuilder("PDF");
        if (facts.pages > 0) {
            line.append(" · ").append(facts.pages)
                .append(facts.pages == 1 ? " page" : " pages");
        }
        line.append(" · ")
            .append(FileAttach.humanBytes(file.length()));
        nameView = FileBoxShell.header(ctx, root,
            R.drawable.ic_file, name, line.toString());

        if (facts.firstPage != null) {
            ImageView img = new ImageView(ctx);
            img.setImageBitmap(facts.firstPage);
            img.setScaleType(ImageView.ScaleType.FIT_CENTER);
            img.setBackgroundColor(0xFFFFFFFF);
            img.setContentDescription(
                "First page of " + name);
            LinearLayout.LayoutParams lp =
                FileBoxShell.previewLp(ctx, PAGE_H_DP);
            img.setLayoutParams(lp);
            img.setOnClickListener(
                v -> FileDoors.open(ctx, file));
            root.addView(img);
        }
        root.setOnClickListener(v -> FileDoors.open(ctx, file));
        FileBoxShell.doors(ctx, root, file);
    }

    /** What the platform gave us about the document:
     *  a page count (0 when unknown) and the first
     *  page as a picture (null when it would not
     *  render). One open of the file serves both. */
    private static final class PageFacts {
        int pages;
        Bitmap firstPage;
    }

    private static PageFacts readFacts(File file) {
        PageFacts facts = new PageFacts();
        ParcelFileDescriptor pfd = null;
        PdfRenderer renderer = null;
        try {
            pfd = ParcelFileDescriptor.open(file,
                ParcelFileDescriptor.MODE_READ_ONLY);
            renderer = new PdfRenderer(pfd);
            facts.pages = renderer.getPageCount();
            if (facts.pages > 0) {
                PdfRenderer.Page page = renderer.openPage(0);
                try {
                    int w = RENDER_W_PX;
                    int h = Math.max(1, (int) (w
                        * ((float) page.getHeight()
                            / page.getWidth())));
                    Bitmap bmp = Bitmap.createBitmap(w, h,
                        Bitmap.Config.ARGB_8888);
                    // Pages render on transparency; a
                    // document page is white.
                    bmp.eraseColor(0xFFFFFFFF);
                    page.render(bmp, null, null,
                        PdfRenderer.Page
                            .RENDER_MODE_FOR_DISPLAY);
                    facts.firstPage = bmp;
                } finally {
                    page.close();
                }
            }
        } catch (Exception e) {
            Core.nativeDiag("pdf box: facts failed for "
                + file.getPath() + ": " + e);
        } finally {
            try {
                if (renderer != null) renderer.close();
                if (pfd != null) pfd.close();
            } catch (Exception ignored) {
                // Closing is best-effort; the facts stand.
            }
        }
        return facts;
    }

    public View view() {
        return root;
    }

    /** The name view, so find-in-chat can read it. */
    public TextView nameView() {
        return nameView;
    }
}
