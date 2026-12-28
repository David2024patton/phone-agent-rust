package net.itak.phoneagent;

import android.os.Bundle;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.TextView;

import org.json.JSONObject;

import java.io.File;

/**
 * Read text in images (KG28): the surface for the
 * original's MODELS settings control of the same name.
 *
 * The switch is the Rust setting image_text_enabled
 * (default on). With it on, a model that cannot see
 * images gets the text read from a picture or a
 * screenshot on this phone instead of the picture, and
 * the view_image_ocr tool can run. The read itself is
 * the documents module's OCR engine; the models state
 * line says whether those models are on the phone yet.
 *
 * The path field and Read button are the proof surface:
 * name one image file on the phone and the block the
 * model would get is shown, exactly as it would ride a
 * message. The tool button runs the same read through
 * the view_image_ocr tool wire.
 */
public class ImageTextActivity extends ForgeBaseActivity {

    private TextView statusView;
    private TextView resultView;
    private EditText pathField;
    private CheckBox enabledBox;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        buildChrome("Read text in images");
        content.addView(bodyText(
            "For models that cannot see images, the text in "
                + "your pictures and screenshots is read on "
                + "this phone and sent instead. Works offline."));
        statusView = statusText();
        content.addView(statusView);
        enabledBox = new CheckBox(this);
        enabledBox.setText("Read text in images");
        enabledBox.setTextColor(UiTheme.COLOR_TEXT);
        enabledBox.setLayoutParams(gapped());
        content.addView(enabledBox);
        TextView save = secondaryBtn("Save");
        save.setOnClickListener(v -> {
            boolean ok = ImageText.saveEnabled(enabledBox.isChecked());
            statusView.setText(ok ? "Saved." : "The setting could not be saved.");
        });
        content.addView(save);
        pathField = field("Image file path on this phone", false);
        content.addView(pathField);
        TextView read = primaryBtn("Read this image");
        read.setOnClickListener(v -> readImage(false));
        content.addView(read);
        TextView tool = secondaryBtn("Run view_image_ocr tool");
        tool.setOnClickListener(v -> readImage(true));
        content.addView(tool);
        resultView = bodyText("");
        content.addView(resultView);
        refresh();
    }

    private void refresh() {
        boolean on = ImageText.isEnabled();
        enabledBox.setChecked(on);
        boolean models = OcrModels.isReady(this);
        statusView.setText("Read text in images is "
            + (on ? "on" : "off") + ". OCR models "
            + (models ? "are on this phone."
                      : "are not on this phone yet; they download "
                        + "in the background after install."));
    }

    private void readImage(final boolean viaTool) {
        final String path = pathField.getText().toString().trim();
        if (path.isEmpty()) {
            resultView.setText("Name one image file first.");
            return;
        }
        resultView.setText("Reading on this phone...");
        new Thread(() -> {
            String shown;
            try {
                File file = new File(path);
                if (viaTool) {
                    JSONObject doc = new JSONObject();
                    doc.put("image", file.getName());
                    doc.put("imagesDir",
                        file.getParentFile() == null
                            ? "" : file.getParentFile().getAbsolutePath());
                    doc.put("modelsDir",
                        OcrModels.dir(this).getAbsolutePath());
                    String answer = Core.nativeViewImageOcrJson(doc.toString());
                    JSONObject out = new JSONObject(answer == null ? "{}" : answer);
                    shown = out.optString("text", "The tool gave no answer.");
                } else {
                    String block = ImageText.blockForImage(
                        this, file.getName(), "", path);
                    shown = block == null
                        ? "The text in that image could not be read on this phone yet."
                        : block;
                }
            } catch (Throwable t) {
                shown = "The read failed: " + t.getClass().getSimpleName();
            }
            final String text = shown;
            runOnUiThread(() -> resultView.setText(text));
        }, "image-text-read").start();
    }
}
