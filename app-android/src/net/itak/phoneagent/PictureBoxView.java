package net.itak.phoneagent;

import android.content.Context;
import android.graphics.Bitmap;
import android.view.View;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.io.File;

/**
 * The picture box (0.36.139): an image in a
 * conversation, shown as the picture, not a file name.
 * The box carries a thumbnail of the real image;
 * tapping it opens the picture full size
 * (BoxFullView). The Open and Share doors ride along
 * for the system viewer and the share sheet.
 *
 * Its road today is the attachment road: a picture the
 * user attached travels as a media item with a real
 * file in the chat-media folder, and a picture a reply
 * names by path resolves the same way. A file that
 * will not decode shows the picture mark and a note in
 * diag rather than a broken box.
 */
public class PictureBoxView {

    /** Thumbnail height: a picture reads at a glance
     *  without taking over the conversation. */
    private static final int THUMB_H_DP = 180;

    private final LinearLayout root;
    private final TextView nameView;

    public PictureBoxView(Context ctx, File file,
            String displayName) {
        root = FileBoxShell.card(ctx);
        String name = displayName == null
            || displayName.isEmpty()
            ? file.getName() : displayName;
        String facts = "Picture · "
            + FileAttach.humanBytes(file.length());
        nameView = FileBoxShell.header(ctx, root,
            R.drawable.ic_image, name, facts);

        Bitmap bmp = BoxFullView.decodeSampled(file,
            ctx.getResources().getDisplayMetrics().widthPixels,
            UiTheme.dp(ctx, THUMB_H_DP) * 2);
        if (bmp != null) {
            ImageView img = new ImageView(ctx);
            img.setImageBitmap(bmp);
            img.setScaleType(ImageView.ScaleType.CENTER_CROP);
            img.setContentDescription(name);
            img.setLayoutParams(
                FileBoxShell.previewLp(ctx, THUMB_H_DP));
            img.setOnClickListener(
                v -> BoxFullView.showImage(ctx, file));
            root.addView(img);
        } else {
            Core.nativeDiag("picture box: image would not "
                + "decode: " + file.getPath());
            TextView note = UiTheme.text(ctx,
                UiTheme.TEXT_SMALL, UiTheme.COLOR_MUTED, false);
            note.setText("This picture cannot be previewed.");
            note.setLayoutParams(FileBoxShell.previewLp(ctx, 0));
            root.addView(note);
        }
        FileBoxShell.doors(ctx, root, file);
    }

    public View view() {
        return root;
    }

    /** The name view, so find-in-chat can read it. */
    public TextView nameView() {
        return nameView;
    }
}
