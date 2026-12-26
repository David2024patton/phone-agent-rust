package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.database.Cursor;
import android.net.Uri;
import android.os.Bundle;
import android.provider.OpenableColumns;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.View;
import android.widget.Button;
import android.widget.CheckBox;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.RadioButton;
import android.widget.RadioGroup;
import android.widget.ScrollView;
import android.widget.Switch;
import android.widget.TextView;

import org.json.JSONArray;
import org.json.JSONObject;

import java.io.ByteArrayOutputStream;
import java.io.InputStream;
import java.nio.charset.StandardCharsets;
import java.util.ArrayList;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Locale;
import java.util.Map;
import java.util.UUID;

/**
 * The Pal editor: one user Pal at a time, grouped the way
 * the original editor groups it. Basics holds the avatar
 * chooser, Name, Description, Instructions (the system
 * prompt), Examples, Persona, Thinking habits, and
 * Starters, one starter per line. Examples and Thinking
 * habits are the Phase 22 addendum three sections:
 * worked examples that show the Pal what good work in
 * its specialty looks like, and how the Pal reasons.
 * Every long-text section (Description, Instructions,
 * Examples, Persona, Thinking habits, Starters) carries
 * the addendum one affordances: a Paste button, an
 * Upload file button reading a text file in, and a live
 * count of characters against the section cap plus the
 * core estimator's token estimate, labeled an estimate.
 * A paste or upload that would pass a cap is refused in
 * a plain popup naming the limit, and the section keeps
 * what it held.
 * Brain holds the brain picker and the thinking chooser.
 * Knowledge holds the Pal's text file snapshots. Tools holds
 * the tool set, Strictness, the capability switches, the
 * memory mode radio, and the shared history switch. Skills
 * holds the Pal's skill snapshots.
 *
 * The Brain row opens the model picker in its provider
 * selection mode and stores the chosen entry's identity the
 * way ModelScope names a pick: the provider id and model id
 * pair (a ProviderStore record id plus its model id for a
 * remote pick, the local provider id plus the file name for
 * an on-device pick). The "Global default" choice in the same
 * dialog clears both, which is how a Pal says it uses
 * whatever brain the app is set to.
 *
 * The thinking chooser sets the level word only. Picking
 * Custom keeps the stored custom thinking map exactly as it
 * was; the other levels leave the map stored too, so no
 * choice in that dialog ever throws the map away.
 *
 * The Tool set is a real picker since Phase 6: one checkbox
 * row per tool family that exists in this build, resolved
 * from the stored value by the core (see Pals.resolveToolSet).
 * The stored value "all" checks every box and carries a note
 * saying so; ids the stored value names that do not exist yet
 * are shown in a note, kept in the saved value, and do
 * nothing. Save rule: the editor always writes the explicit
 * comma-joined list of checked family ids, with any unknown
 * ids kept after them, or "none" when that list is empty.
 * The editor never writes "all"; "all" stays a hand-writable
 * value the resolver understands, and saving an "all" Pal
 * writes its families out explicitly. Strictness is a chooser
 * over the four ladder rung names, with the plain note that a
 * Pal can only raise the floor and Full access needs the
 * ladder itself at Full access.
 *
 * Knowledge files arrive as text, as PDFs, or as document
 * photos: the file picker offers all three, a PDF is read
 * through the documents module (core/27-documents, text
 * layer first and OCR for scanned pages), a photo is read
 * through OCR, and whatever either path cannot read is
 * refused with the module's plain reason in a popup.
 * Pasted text is the other way in. The caps are eight files, 32,000 chars per file,
 * and 96,000 chars across the Pal, each enforced with a
 * plain popup. Skills are snapshots: the picker lists the
 * playbooks the Skills screen lists, and picking one copies
 * its name and instruction text into the Pal, capped at six
 * snapshots, 8,000 chars each, 24,000 chars in total.
 *
 * The editor also opens on an unsaved draft (a duplicate):
 * the draft Pal rides the intent as its full JSON, Save
 * writes it as a new user Pal, and backing out stores
 * nothing.
 *
 * Save refuses an empty name with a plain words popup, and a
 * core refusal from Pals.saveUserPal surfaces as a plain
 * popup too. A built-in Pal can be opened here only
 * defensively; its fields are shown disabled and there is no
 * Save, because built-ins ship as core data and are not
 * editable.
 */
public class PalEditActivity extends Activity {

    public static final String EXTRA_PAL_ID = "pal_id";
    public static final String EXTRA_PAL_JSON = "pal_json";

    private static final int REQ_KNOWLEDGE_DOC = 71;
    private static final int REQ_SECTION_DOC = 72;

    // The long-text section caps, mirroring the core's
    // Pal::validate limits (core/15-pals pal.rs). The core
    // enforces them at save; the editor mirrors them so a
    // paste or an upload that would pass a cap can be
    // refused plainly at fill time, the addendum one rule.
    private static final int MAX_DESCRIPTION_CHARS = 240;
    private static final int MAX_SYSTEM_PROMPT_CHARS = 8_000;
    private static final int MAX_PERSONA_CHARS = 2_000;
    private static final int MAX_EXAMPLES_CHARS = 16_000;
    private static final int MAX_THINKING_HABITS_CHARS = 2_000;

    private static final int MAX_KNOWLEDGE_FILES = 8;
    private static final int MAX_KNOWLEDGE_FILE_CHARS = 32_000;
    private static final int MAX_KNOWLEDGE_TOTAL_CHARS = 96_000;
    private static final int MAX_SKILLS = 6;
    private static final int MAX_SKILL_CHARS = 8_000;
    private static final int MAX_SKILL_TOTAL_CHARS = 24_000;

    /** Display label for one thinking level word, in the
     *  ladder's own spelling. */
    private static String thinkingLabel(String word) {
        if ("off".equals(word)) return "Off";
        if ("minimal".equals(word)) return "Minimal";
        if ("low".equals(word)) return "Low";
        if ("medium".equals(word)) return "Medium";
        if ("high".equals(word)) return "High";
        if ("xhigh".equals(word)) return "X-High";
        if ("max".equals(word)) return "Max";
        if ("ultra".equals(word)) return "Ultra";
        if ("custom".equals(word)) return "Custom";
        return "Off";
    }

    /** The level words the chooser offers as new picks: the
     *  full NG10 ladder plus Custom. Ultra is readable for
     *  older settings but is not offered as a new pick; a
     *  Pal already carrying it keeps it in the list (see
     *  chooseThinking) so it is never silently rewritten. */
    private static final String[] THINKING_PICK_WORDS = {
        "off", "minimal", "low", "medium", "high", "xhigh",
        "max", "custom",
    };
    private static final String[] MEMORY_LABELS = {
        "Private", "Shared", "Off",
    };
    private static final String[] CAPABILITY_LABELS = {
        "Web", "Images", "GitHub",
    };

    /** One long-text editor section carrying the paste,
     *  upload, and live count affordances (Phase 22
     *  addendum one): its input, its count line, its
     *  display name for refusal popups, and its character
     *  cap. A cap of 0 marks the composite Starters cap
     *  (four starters of at most 200 characters each),
     *  which fillSection checks in its own shape and the
     *  save path enforces. */
    private static final class TextSection {
        final EditText input;
        final TextView count;
        final String name;
        final int cap;

        TextSection(EditText input, TextView count,
                    String name, int cap) {
            this.input = input;
            this.count = count;
            this.name = name;
            this.cap = cap;
        }
    }

    public static void open(Context ctx, String palId) {
        Intent i = new Intent(ctx, PalEditActivity.class);
        i.putExtra(EXTRA_PAL_ID, palId == null ? "" : palId);
        ctx.startActivity(i);
    }

    /** Open the editor on an unsaved draft Pal, such as a
     *  duplicate. Save writes it; backing out stores nothing. */
    public static void openDraft(Context ctx, Pals.Pal draft) {
        Intent i = new Intent(ctx, PalEditActivity.class);
        i.putExtra(EXTRA_PAL_ID, "");
        i.putExtra(EXTRA_PAL_JSON,
            draft == null ? "" : Pals.palToJson(draft));
        ctx.startActivity(i);
    }

    private EditText nameInput;
    private EditText descriptionInput;
    private EditText promptInput;
    private EditText personaInput;
    private EditText examplesInput;
    private EditText habitsInput;
    private EditText startersInput;
    /** The Paste and Upload file buttons of every long-text
     *  section, kept so a built-in's editor can disable them
     *  with the rest of the form. */
    private final List<Button> sectionButtons = new ArrayList<>();
    /** The section an in-flight upload pick will fill. */
    private TextSection pendingUpload;
    private TextView brainValue;
    private Button avatarButton;
    private Button thinkingButton;
    private Button strictnessButton;
    private LinearLayout knowledgeHost;
    private LinearLayout skillsHost;

    private String editingId = "";
    private boolean editingBuiltin;
    private String avatar = Pals.DEFAULT_AVATAR;
    private String brainProviderId = "";
    private String brainModelId = "";
    private String thinking = "off";
    private final Map<String, String> thinkingCustom =
        new LinkedHashMap<>();
    private int strictness = UiSettings.RUNG_CONFIRM_RISKY;
    private final List<CheckBox> toolBoxes = new ArrayList<>();
    private final List<String> toolBoxIds = new ArrayList<>();
    private List<String> unknownToolIds = new ArrayList<>();
    private final List<Switch> capabilitySwitches = new ArrayList<>();
    private RadioGroup memoryGroup;
    private Switch sharedHistorySwitch;
    private final List<Pals.KnowledgeFile> knowledge =
        new ArrayList<>();
    private final List<Pals.SkillSnap> skills = new ArrayList<>();
    /** Skill access (Phase 22 addendum one): the mode
     *  word and the chosen-set text field, one ref per
     *  line as "name | source". */
    private String skillAccessMode = Pals.SKILL_ACCESS_CHOSEN;
    private String skillAccessChosenText = "";
    private Button skillAccessButton;
    private android.widget.EditText skillAccessInput;

    private final ModelPickerSheet.Callback pickerCallback =
        new ModelPickerSheet.Callback() {
            @Override public void onPick(ModelEntry e) {
                brainProviderId = ModelScope.providerIdFor(e);
                brainModelId = ModelScope.modelIdFor(e);
                refreshBrainLine();
            }
            @Override public void onDownload(ModelEntry e) {
                Core.nativeDiag("pals: editor picker download "
                    + "handed back to the picker flow");
            }
        };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        Core.setup(this);
        super.onCreate(savedInstanceState);

        String draftJson = getIntent() == null ? ""
            : orEmpty(getIntent().getStringExtra(EXTRA_PAL_JSON));
        String wanted = getIntent() == null ? ""
            : orEmpty(getIntent().getStringExtra(EXTRA_PAL_ID));
        Pals.Pal existing = null;
        if (!draftJson.isEmpty()) {
            existing = Pals.palFromJson(draftJson);
        } else if (!wanted.isEmpty()) {
            existing = Pals.load(this).find(wanted);
        }
        if (existing != null) {
            editingId = orEmpty(existing.id);
            editingBuiltin = existing.builtin;
            brainProviderId = orEmpty(existing.providerId);
            brainModelId = orEmpty(existing.modelId);
            strictness = clampRung(existing.strictness);
            avatar = existing.avatar == null
                || existing.avatar.isEmpty()
                ? Pals.DEFAULT_AVATAR : existing.avatar;
            thinking = existing.thinking == null
                || existing.thinking.isEmpty()
                ? "off" : existing.thinking;
            if (existing.thinkingCustom != null) {
                thinkingCustom.putAll(existing.thinkingCustom);
            }
            if (existing.knowledge != null) {
                for (Pals.KnowledgeFile k : existing.knowledge) {
                    if (k == null) continue;
                    knowledge.add(new Pals.KnowledgeFile(
                        orEmpty(k.id), orEmpty(k.name),
                        orEmpty(k.text)));
                }
            }
            if (existing.skills != null) {
                for (Pals.SkillSnap s : existing.skills) {
                    if (s == null) continue;
                    skills.add(new Pals.SkillSnap(
                        orEmpty(s.name), orEmpty(s.content)));
                }
            }
            if (existing.skillAccessMode != null
                    && !existing.skillAccessMode.isEmpty()) {
                skillAccessMode = existing.skillAccessMode;
            }
            if (existing.skillAccessChosen != null) {
                StringBuilder sb = new StringBuilder();
                for (Pals.SkillRef r : existing.skillAccessChosen) {
                    if (r == null) continue;
                    if (sb.length() > 0) sb.append("\n");
                    sb.append(orEmpty(r.name)).append(" | ")
                        .append(orEmpty(r.source));
                }
                skillAccessChosenText = sb.toString();
            }
        }
        Core.nativeDiag(existing == null
            ? "pals: editor opened for a new Pal"
            : "pals: editor opened for Pal " + editingId);

        ScrollView scroll = new ScrollView(this);
        scroll.setBackgroundColor(UiTheme.COLOR_BG);
        LinearLayout root = new LinearLayout(this);
        root.setOrientation(LinearLayout.VERTICAL);
        root.setBackgroundColor(UiTheme.COLOR_BG);
        int pad = UiTheme.dp(this, UiTheme.PAD_ROOT);
        root.setPadding(pad, pad, pad, pad);
        scroll.addView(root);

        root.addView(BackBar.build(this,
            existing == null ? "New Pro" : "Edit Pro",
            UiTheme.COLOR_TEXT));

        if (editingBuiltin) {
            TextView note = UiTheme.text(this, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_WARNING, false);
            note.setText("Built-in Pros ship with the app and "
                + "cannot be edited or deleted.");
            root.addView(withGap(note));
        }

        // Basics group.
        root.addView(fieldLabel("Basics"));

        root.addView(fieldLabel("Avatar"));
        avatarButton = UiTheme.secondaryButton(this, "");
        avatarButton.setOnClickListener(v -> chooseAvatar());
        root.addView(withGap(avatarButton));
        refreshAvatarButton();

        root.addView(fieldLabel("Name"));
        nameInput = field("Pro name");
        if (existing != null) nameInput.setText(existing.name);
        root.addView(withGap(nameInput));

        root.addView(fieldLabel("Description"));
        descriptionInput = field("What this Pro is for, in one line");
        descriptionInput.setSingleLine(false);
        descriptionInput.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        descriptionInput.setMinLines(2);
        descriptionInput.setGravity(android.view.Gravity.TOP);
        if (existing != null) {
            descriptionInput.setText(existing.description);
        }
        root.addView(withGap(descriptionInput));
        addSectionTools(root, descriptionInput, "The description",
            MAX_DESCRIPTION_CHARS);

        root.addView(fieldLabel("Instructions"));
        promptInput = field("What this Pro should be and do");
        promptInput.setSingleLine(false);
        promptInput.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        promptInput.setMinLines(4);
        promptInput.setGravity(android.view.Gravity.TOP);
        if (existing != null) {
            promptInput.setText(existing.systemPrompt);
        }
        root.addView(withGap(promptInput));
        addSectionTools(root, promptInput, "The instructions",
            MAX_SYSTEM_PROMPT_CHARS);

        root.addView(fieldLabel("Examples"));
        examplesInput = field("Worked examples of good work "
            + "in this Pal's specialty");
        examplesInput.setSingleLine(false);
        examplesInput.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        examplesInput.setMinLines(4);
        examplesInput.setGravity(android.view.Gravity.TOP);
        if (existing != null) {
            examplesInput.setText(existing.examples);
        }
        root.addView(withGap(examplesInput));
        addSectionTools(root, examplesInput, "The examples",
            MAX_EXAMPLES_CHARS);

        root.addView(fieldLabel("Persona"));
        personaInput = field("How this Pro talks and comes across");
        personaInput.setSingleLine(false);
        personaInput.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        personaInput.setMinLines(2);
        personaInput.setGravity(android.view.Gravity.TOP);
        if (existing != null) personaInput.setText(existing.persona);
        root.addView(withGap(personaInput));
        addSectionTools(root, personaInput, "The persona",
            MAX_PERSONA_CHARS);

        root.addView(fieldLabel("Thinking habits"));
        habitsInput = field("How this Pal reasons: what it "
            + "checks first, when it asks instead of guessing");
        habitsInput.setSingleLine(false);
        habitsInput.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        habitsInput.setMinLines(2);
        habitsInput.setGravity(android.view.Gravity.TOP);
        if (existing != null) {
            habitsInput.setText(existing.thinkingHabits);
        }
        root.addView(withGap(habitsInput));
        addSectionTools(root, habitsInput, "The thinking habits",
            MAX_THINKING_HABITS_CHARS);

        root.addView(fieldLabel("Starters, one per line"));
        startersInput = field("A first message a tap can send");
        startersInput.setSingleLine(false);
        startersInput.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        startersInput.setMinLines(3);
        startersInput.setGravity(android.view.Gravity.TOP);
        if (existing != null && existing.starters != null) {
            startersInput.setText(
                String.join("\n", existing.starters));
        }
        root.addView(withGap(startersInput));
        addSectionTools(root, startersInput, "The starters", 0);
        TextView startersNote = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        startersNote.setText("Up to four starters, each up to "
            + "200 characters.");
        root.addView(withGap(startersNote));

        // Brain group.
        root.addView(fieldLabel("Brain"));

        brainValue = UiTheme.text(this, UiTheme.TEXT_BODY,
            UiTheme.COLOR_TEXT, false);
        root.addView(withGap(brainValue));
        Button chooseBrain = UiTheme.secondaryButton(this,
            "Choose brain");
        chooseBrain.setOnClickListener(v -> chooseBrain());
        root.addView(withGap(chooseBrain));
        refreshBrainLine();

        root.addView(fieldLabel("Thinking"));
        thinkingButton = UiTheme.secondaryButton(this, "");
        thinkingButton.setOnClickListener(v -> chooseThinking());
        root.addView(withGap(thinkingButton));
        refreshThinkingButton();
        TextView thinkingNote = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        thinkingNote.setText("Custom uses the custom thinking "
            + "values stored with this Pro. Choosing any level "
            + "here leaves those stored values untouched.");
        root.addView(withGap(thinkingNote));

        // Knowledge group.
        root.addView(fieldLabel("Knowledge"));
        TextView knowledgeNote = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        knowledgeNote.setText("Text this Pro can look things up "
            + "in, from text files, PDFs, and photos of "
            + "documents. Up to eight files, 32,000 characters "
            + "each, 96,000 characters across the Pro.");
        root.addView(withGap(knowledgeNote));
        knowledgeHost = new LinearLayout(this);
        knowledgeHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(withGap(knowledgeHost));
        rebuildKnowledge();
        Button addKnowledge = UiTheme.secondaryButton(this,
            "Add knowledge");
        addKnowledge.setOnClickListener(v -> chooseKnowledgeAdd());
        root.addView(withGap(addKnowledge));

        // Tools group.
        root.addView(fieldLabel("Tools"));
        root.addView(fieldLabel("Tool set"));
        String storedToolSet = existing == null
            ? Pals.TOOL_SET_NONE : orEmpty(existing.toolSet);
        Pals.ToolSetResolution resolved =
            Pals.resolveToolSet(storedToolSet);
        unknownToolIds = resolved.unknown;
        if (Pals.TOOL_SET_ALL.equals(storedToolSet.trim())) {
            TextView allNote = UiTheme.text(this, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_MUTED, false);
            allNote.setText("This Pro uses every tool family "
                + "that exists, so every box below is checked.");
            root.addView(withGap(allNote));
        }
        for (Map.Entry<String, String> family
                : resolved.known.entrySet()) {
            CheckBox box = new CheckBox(this);
            box.setText(family.getValue());
            box.setTextColor(UiTheme.COLOR_TEXT);
            box.setTextSize(UiTheme.TEXT_BODY);
            box.setChecked(resolved.families.contains(family.getKey()));
            toolBoxes.add(box);
            toolBoxIds.add(family.getKey());
            root.addView(withGap(box));
        }
        if (resolved.known.isEmpty()) {
            TextView noTools = UiTheme.text(this, UiTheme.TEXT_NOTE,
                UiTheme.COLOR_MUTED, false);
            noTools.setText("No tool families could be read "
                + "from the core, so this list is empty for now.");
            root.addView(withGap(noTools));
        }
        if (!resolved.unknown.isEmpty()) {
            TextView unknownNote = UiTheme.text(this,
                UiTheme.TEXT_NOTE, UiTheme.COLOR_MUTED, false);
            unknownNote.setText("This Pro also names "
                + String.join(", ", resolved.unknown)
                + ", which do not exist yet. They are kept in "
                + "the saved value and do nothing.");
            root.addView(withGap(unknownNote));
        }

        root.addView(fieldLabel("Strictness"));
        strictnessButton = UiTheme.secondaryButton(this, "");
        strictnessButton.setOnClickListener(v -> chooseStrictness());
        root.addView(withGap(strictnessButton));
        refreshStrictnessButton();
        TextView strictNote = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        strictNote.setText("A Pro can only raise the floor the "
            + "permission ladder sets, never lower it. Full "
            + "access takes effect only when the ladder itself "
            + "is set to Full access.");
        root.addView(withGap(strictNote));

        root.addView(fieldLabel("Capabilities"));
        List<String> storedCaps = existing == null
            ? new Pals.Pal().capabilities : existing.capabilities;
        for (int i = 0; i < Pals.CAPABILITIES.length; i++) {
            Switch sw = new Switch(this);
            sw.setText(CAPABILITY_LABELS[i]);
            sw.setTextColor(UiTheme.COLOR_TEXT);
            sw.setTextSize(UiTheme.TEXT_BODY);
            sw.setChecked(storedCaps != null
                && storedCaps.contains(Pals.CAPABILITIES[i]));
            capabilitySwitches.add(sw);
            root.addView(withGap(sw));
        }

        root.addView(fieldLabel("Memory"));
        memoryGroup = new RadioGroup(this);
        memoryGroup.setOrientation(RadioGroup.VERTICAL);
        String storedMemory = existing == null
            ? "private" : orEmpty(existing.memoryMode);
        for (int i = 0; i < Pals.MEMORY_MODES.length; i++) {
            RadioButton rb = new RadioButton(this);
            rb.setText(MEMORY_LABELS[i]);
            rb.setTextColor(UiTheme.COLOR_TEXT);
            rb.setTextSize(UiTheme.TEXT_BODY);
            rb.setId(View.generateViewId());
            memoryGroup.addView(rb);
            if (Pals.MEMORY_MODES[i].equals(storedMemory)) {
                memoryGroup.check(rb.getId());
            }
        }
        if (memoryGroup.getCheckedRadioButtonId() == -1
                && memoryGroup.getChildCount() > 0) {
            memoryGroup.check(memoryGroup.getChildAt(0).getId());
        }
        root.addView(withGap(memoryGroup));

        sharedHistorySwitch = new Switch(this);
        sharedHistorySwitch.setText("Shared history");
        sharedHistorySwitch.setTextColor(UiTheme.COLOR_TEXT);
        sharedHistorySwitch.setTextSize(UiTheme.TEXT_BODY);
        sharedHistorySwitch.setChecked(
            existing != null && existing.sharedHistory);
        root.addView(withGap(sharedHistorySwitch));
        TextView historyNote = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        historyNote.setText("Shared history lets this Pro's "
            + "chats read history from chats that carry no Pro. "
            + "Off keeps its history to chats with this same Pro.");
        root.addView(withGap(historyNote));

        // Skills group.
        root.addView(fieldLabel("Skills"));
        TextView skillsNote = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        skillsNote.setText("Playbook snapshots this Pro carries "
            + "as instructions. Up to six, 8,000 characters each, "
            + "24,000 characters across the Pro.");
        root.addView(withGap(skillsNote));
        skillsHost = new LinearLayout(this);
        skillsHost.setOrientation(LinearLayout.VERTICAL);
        root.addView(withGap(skillsHost));
        rebuildSkills();
        Button addSkill = UiTheme.secondaryButton(this, "Add a skill");
        addSkill.setOnClickListener(v -> chooseSkill());
        root.addView(withGap(addSkill));

        // Skill access group (Phase 22 addendum one): the
        // whole live library, or a chosen set named here.
        // The default is a chosen set, and an empty chosen
        // set means the snapshots above only, which is the
        // reach every Pro had before this field existed.
        root.addView(fieldLabel("Skill access"));
        TextView accessNote = UiTheme.text(this, UiTheme.TEXT_NOTE,
            UiTheme.COLOR_MUTED, false);
        accessNote.setText("Library skills this Pro may "
            + "load live, beyond its snapshots. A disabled "
            + "skill, and a changed skill whose new text is "
            + "unapproved, cannot be loaded either way.");
        root.addView(withGap(accessNote));
        skillAccessButton = UiTheme.secondaryButton(this, "");
        skillAccessButton.setOnClickListener(v -> {
            skillAccessMode = Pals.SKILL_ACCESS_LIBRARY.equals(
                skillAccessMode)
                ? Pals.SKILL_ACCESS_CHOSEN
                : Pals.SKILL_ACCESS_LIBRARY;
            refreshSkillAccessButton();
        });
        root.addView(withGap(skillAccessButton));
        refreshSkillAccessButton();
        skillAccessInput = new android.widget.EditText(this);
        skillAccessInput.setHint("Chosen skills, one per line: "
            + "name | source (built_in, user, or project)");
        skillAccessInput.setMinLines(2);
        skillAccessInput.setText(skillAccessChosenText);
        root.addView(withGap(skillAccessInput));

        if (!editingBuiltin) {
            Button save = UiTheme.primaryButton(this, "Save Pro");
            save.setOnClickListener(v -> save());
            root.addView(withGap(save));
        } else {
            nameInput.setEnabled(false);
            descriptionInput.setEnabled(false);
            promptInput.setEnabled(false);
            personaInput.setEnabled(false);
            examplesInput.setEnabled(false);
            habitsInput.setEnabled(false);
            startersInput.setEnabled(false);
            for (Button b : sectionButtons) b.setEnabled(false);
            avatarButton.setEnabled(false);
            chooseBrain.setEnabled(false);
            thinkingButton.setEnabled(false);
            strictnessButton.setEnabled(false);
            addKnowledge.setEnabled(false);
            addSkill.setEnabled(false);
            skillAccessButton.setEnabled(false);
            skillAccessInput.setEnabled(false);
            for (CheckBox box : toolBoxes) box.setEnabled(false);
            for (Switch sw : capabilitySwitches) sw.setEnabled(false);
            for (int i = 0; i < memoryGroup.getChildCount(); i++) {
                memoryGroup.getChildAt(i).setEnabled(false);
            }
            sharedHistorySwitch.setEnabled(false);
        }

        setContentView(scroll);
    }

    // Choosers

    private void chooseAvatar() {
        String[] labels = new String[Pals.AVATARS.length];
        for (int i = 0; i < labels.length; i++) {
            labels[i] = capitalize(Pals.AVATARS[i]);
        }
        new AlertDialog.Builder(this)
            .setTitle("Avatar")
            .setItems(labels, (d, which) -> {
                avatar = Pals.AVATARS[which];
                refreshAvatarButton();
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void chooseThinking() {
        // The pick list is the full ladder plus Custom; a
        // stored Ultra (readable, never a new pick) is
        // included when this Pal already carries it, so the
        // checked row is the stored word and picking nothing
        // changes nothing.
        java.util.List<String> words =
            new java.util.ArrayList<>();
        for (String w : THINKING_PICK_WORDS) words.add(w);
        if ("ultra".equals(thinking)) {
            words.add(words.size() - 1, "ultra");
        }
        String[] labels = new String[words.size()];
        int current = 0;
        for (int i = 0; i < words.size(); i++) {
            labels[i] = thinkingLabel(words.get(i));
            if (words.get(i).equals(thinking)) current = i;
        }
        final java.util.List<String> pickWords = words;
        new AlertDialog.Builder(this)
            .setTitle("Thinking")
            .setSingleChoiceItems(labels, current,
                (d, which) -> {
                    // Only the level word changes here. The
                    // stored custom map rides along untouched,
                    // whichever level is picked.
                    thinking = pickWords.get(which);
                    refreshThinkingButton();
                    d.dismiss();
                })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void chooseBrain() {
        new AlertDialog.Builder(this)
            .setTitle("Brain for this Pro")
            .setItems(new String[]{
                "Global default",
                "Pick a model...",
            }, (d, which) -> {
                if (which == 0) {
                    brainProviderId = "";
                    brainModelId = "";
                    refreshBrainLine();
                } else {
                    List<ModelEntry> models = ModelCatalog.load(this);
                    String currentFile =
                        ModelScope.LOCAL_PROVIDER_ID.equals(brainProviderId)
                            ? brainModelId : "";
                    ModelPickerSheet.show(this, models, currentFile,
                        pickerCallback, true);
                }
            })
            .show();
    }

    private void chooseStrictness() {
        new AlertDialog.Builder(this)
            .setTitle("Strictness")
            .setSingleChoiceItems(UiSettings.RUNG_NAMES, strictness,
                (d, which) -> {
                    strictness = which;
                    refreshStrictnessButton();
                    d.dismiss();
                })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void refreshAvatarButton() {
        avatarButton.setText(capitalize(avatar));
    }

    private void refreshThinkingButton() {
        thinkingButton.setText(thinkingLabel(thinking));
    }

    private void refreshBrainLine() {
        Pals.Pal probe = new Pals.Pal();
        probe.providerId = brainProviderId;
        probe.modelId = brainModelId;
        brainValue.setText(Pals.brainSummary(this, probe));
    }

    private void refreshStrictnessButton() {
        strictnessButton.setText(
            UiSettings.RUNG_NAMES[clampRung(strictness)]);
    }

    private static String capitalize(String s) {
        if (s == null || s.isEmpty()) return "";
        return Character.toUpperCase(s.charAt(0)) + s.substring(1);
    }

    // Long-text section tools: paste, upload, live count
    // (Phase 22 addendum one, extended to the Examples and
    // Thinking habits sections by addendum three).

    /** Add the Paste and Upload file buttons and the live
     *  count line under one long-text section. The count
     *  updates on every edit, typed, pasted, or uploaded.
     *  The buttons fill the section only through
     *  fillSection, so a fill that would pass the cap is
     *  refused plainly and the section keeps what it held;
     *  the editor never clamps a fill silently. */
    private void addSectionTools(LinearLayout root, EditText input,
                                 String name, int cap) {
        final TextView count = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, false);
        final TextSection section =
            new TextSection(input, count, name, cap);
        input.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s,
                    int start, int n, int after) {}
            @Override public void onTextChanged(CharSequence s,
                    int start, int before, int n) {}
            @Override public void afterTextChanged(Editable s) {
                count.setText(countLine(
                    s == null ? "" : s.toString(), section.cap));
            }
        });
        count.setText(countLine(input.getText() == null
            ? "" : input.getText().toString(), cap));
        LinearLayout row = new LinearLayout(this);
        row.setOrientation(LinearLayout.HORIZONTAL);
        Button paste = UiTheme.secondaryButton(this, "Paste");
        LinearLayout.LayoutParams pasteLp =
            new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        paste.setLayoutParams(pasteLp);
        paste.setOnClickListener(v -> pasteInto(section));
        row.addView(paste);
        Button upload = UiTheme.secondaryButton(this, "Upload file");
        LinearLayout.LayoutParams uploadLp =
            new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f);
        uploadLp.leftMargin = UiTheme.dp(this, UiTheme.GAP);
        upload.setLayoutParams(uploadLp);
        upload.setOnClickListener(v -> pickInto(section));
        row.addView(upload);
        sectionButtons.add(paste);
        sectionButtons.add(upload);
        root.addView(withGap(row));
        root.addView(withGap(count));
    }

    /** The live count line under a long-text section:
     *  characters against the section cap (the bare
     *  character count for the composite Starters cap) and
     *  the token estimate from the core estimator, labeled
     *  an estimate in words. Characters are code points,
     *  the count the core's caps use. The estimate seam is
     *  the count's source; the fallback arithmetic beside
     *  it is the same chars-over-four rule, kept only so a
     *  native failure still shows a count instead of
     *  crashing the editor. */
    private String countLine(String text, int cap) {
        int chars = charCount(text);
        long tokens;
        try {
            tokens = Core.nativeEstimateTokens(text);
        } catch (Throwable t) {
            tokens = (chars + 3L) / 4L;
        }
        if (cap > 0) {
            return String.format(Locale.US,
                "%,d of %,d characters, about %,d tokens (estimate)",
                chars, cap, tokens);
        }
        return String.format(Locale.US,
            "%,d characters, about %,d tokens (estimate)",
            chars, tokens);
    }

    /** Character count the way the core counts: Unicode
     *  code points, not UTF-16 units. */
    private static int charCount(String text) {
        return text.codePointCount(0, text.length());
    }

    private void pasteInto(TextSection section) {
        ClipboardManager clip = (ClipboardManager)
            getSystemService(Context.CLIPBOARD_SERVICE);
        ClipData data = clip == null ? null : clip.getPrimaryClip();
        if (data == null || data.getItemCount() == 0
                || data.getItemAt(0) == null
                || data.getItemAt(0).getText() == null) {
            popup("Nothing to paste",
                "The clipboard holds no text right now, so "
                + "nothing was filled in.");
            return;
        }
        fillSection(section,
            data.getItemAt(0).getText().toString());
    }

    private void pickInto(TextSection section) {
        pendingUpload = section;
        Intent pick = new Intent(Intent.ACTION_OPEN_DOCUMENT);
        pick.addCategory(Intent.CATEGORY_OPENABLE);
        pick.setType("*/*");
        pick.putExtra(Intent.EXTRA_MIME_TYPES,
            new String[]{"text/*"});
        startActivityForResult(pick, REQ_SECTION_DOC);
    }

    /** Read a picked file into one long-text section. The
     *  read is the knowledge import's UTF-8 road
     *  (readPickedBytes under a byte bound of four bytes
     *  per allowed character plus slack). A file that is
     *  not readable text, by its mime or its name, or that
     *  decodes with a NUL byte in it, refuses in a plain
     *  popup; a readable file still passes through
     *  fillSection, so the cap refusal is the same one a
     *  paste gets. */
    private void readSectionFile(TextSection section, Uri uri) {
        String name = displayName(uri);
        String mime = null;
        try {
            mime = getContentResolver().getType(uri);
        } catch (Throwable ignored) {}
        String lower = name.toLowerCase(Locale.US);
        boolean looksText = (mime != null
                && mime.startsWith("text/"))
            || lower.endsWith(".txt") || lower.endsWith(".md")
            || lower.endsWith(".text")
            || lower.endsWith(".markdown");
        if (!looksText) {
            popup("That file cannot be used here",
                "This section takes a text file, and " + name
                + " is not one. The section keeps what it held.");
            return;
        }
        long byteCap = section.cap > 0
            ? section.cap * 4L + 4096L : 8192L;
        byte[] bytes = readPickedBytes(uri, byteCap);
        if (bytes == null) {
            popup("That file could not be read",
                "The file could not be read, or it is larger "
                + "than this section can hold. The section "
                + "keeps what it held.");
            return;
        }
        String text = new String(bytes, StandardCharsets.UTF_8);
        if (text.startsWith("\uFEFF")) text = text.substring(1);
        if (text.indexOf('\0') >= 0) {
            popup("That file cannot be used here",
                "This section takes a text file, and " + name
                + " does not read as text. The section keeps "
                + "what it held.");
            return;
        }
        fillSection(section, text);
    }

    /** Fill one section from a paste or an upload. Text
     *  that would put the section over its cap is refused
     *  in a plain popup naming the limit, and the section
     *  keeps what it held. The Starters cap is composite,
     *  so its check is its own shape: at most four
     *  non-empty lines of at most 200 characters each,
     *  the same shape the save path enforces. */
    private void fillSection(TextSection section, String text) {
        if (section.cap == 0) {
            int lines = 0;
            boolean tooLong = false;
            for (String line : text.split("\n")) {
                String s = line.trim();
                if (s.isEmpty()) continue;
                lines++;
                if (charCount(s) > 200) tooLong = true;
            }
            if (lines > 4 || tooLong) {
                popup("Those starters do not fit",
                    "Starters allow at most four starters of "
                    + "at most 200 characters each. The "
                    + "section keeps what it held.");
                return;
            }
        } else if (charCount(text) > section.cap) {
            popup("That text is too long",
                section.name + " can hold at most "
                + String.format(Locale.US, "%,d", section.cap)
                + " characters. This text has "
                + String.format(Locale.US, "%,d", charCount(text))
                + ". The section keeps what it held.");
            return;
        }
        section.input.setText(text);
    }

    // Knowledge

    private void rebuildKnowledge() {
        if (knowledgeHost == null) return;
        knowledgeHost.removeAllViews();
        if (knowledge.isEmpty()) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            none.setText("No knowledge files yet.");
            knowledgeHost.addView(none);
            return;
        }
        for (final Pals.KnowledgeFile k : knowledge) {
            LinearLayout row = new LinearLayout(this);
            row.setOrientation(LinearLayout.HORIZONTAL);
            TextView label = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_TEXT, false);
            label.setText(k.name + " (" + k.text.length()
                + " characters)");
            label.setLayoutParams(new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
            row.addView(label);
            Button remove = UiTheme.secondaryButton(this, "Remove");
            remove.setOnClickListener(v -> {
                knowledge.remove(k);
                rebuildKnowledge();
            });
            row.addView(remove);
            knowledgeHost.addView(withGap(row));
        }
    }

    private void chooseKnowledgeAdd() {
        if (knowledge.size() >= MAX_KNOWLEDGE_FILES) {
            popup("Knowledge is full",
                "This Pro already holds eight knowledge files. "
                + "Remove one before adding another.");
            return;
        }
        new AlertDialog.Builder(this)
            .setTitle("Add knowledge")
            .setItems(new String[]{
                "Pick a file (text, PDF, or photo)",
                "Paste text",
            }, (d, which) -> {
                if (which == 0) {
                    Intent pick =
                        new Intent(Intent.ACTION_OPEN_DOCUMENT);
                    pick.addCategory(Intent.CATEGORY_OPENABLE);
                    pick.setType("*/*");
                    pick.putExtra(Intent.EXTRA_MIME_TYPES,
                        new String[]{"text/*", "application/pdf",
                            "image/*"});
                    startActivityForResult(pick, REQ_KNOWLEDGE_DOC);
                } else {
                    showPasteKnowledge();
                }
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    private void showPasteKnowledge() {
        LinearLayout box = new LinearLayout(this);
        box.setOrientation(LinearLayout.VERTICAL);
        int pad = UiTheme.dp(this, UiTheme.PAD_CARD);
        box.setPadding(pad, pad, pad, pad);
        final EditText nameField = field("File name");
        box.addView(nameField);
        final EditText textField = field("The text itself");
        textField.setSingleLine(false);
        textField.setInputType(InputType.TYPE_CLASS_TEXT
            | InputType.TYPE_TEXT_FLAG_MULTI_LINE);
        textField.setMinLines(5);
        textField.setGravity(android.view.Gravity.TOP);
        box.addView(textField);
        new AlertDialog.Builder(this)
            .setTitle("Paste knowledge")
            .setView(box)
            .setPositiveButton("Add", (d, which) -> {
                String name = nameField.getText() == null
                    ? "" : nameField.getText().toString().trim();
                String text = textField.getText() == null
                    ? "" : textField.getText().toString();
                if (name.isEmpty()) name = "pasted.txt";
                addKnowledge(name, text);
            })
            .setNegativeButton("Cancel", null)
            .show();
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode,
                                      Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode == REQ_SECTION_DOC) {
            TextSection target = pendingUpload;
            pendingUpload = null;
            if (resultCode == RESULT_OK && data != null
                    && data.getData() != null && target != null) {
                readSectionFile(target, data.getData());
            }
            return;
        }
        if (requestCode != REQ_KNOWLEDGE_DOC) return;
        if (resultCode != RESULT_OK || data == null
                || data.getData() == null) {
            return;
        }
        readKnowledgeFile(data.getData());
    }

    /** Read a picked knowledge file. Text reads as UTF-8
     *  directly. A PDF goes through the documents module
     *  (text layer first, OCR for scanned pages when the
     *  models are on the phone), and a photo goes through
     *  OCR; the module's plain refusals surface verbatim.
     *  Anything else is refused with a plain popup. */
    private void readKnowledgeFile(Uri uri) {
        String name = displayName(uri);
        String mime = null;
        try {
            mime = getContentResolver().getType(uri);
        } catch (Throwable ignored) {}
        boolean pdfName = name.toLowerCase().endsWith(".pdf");
        boolean isPdf = "application/pdf".equals(mime) || pdfName;
        boolean isImage = mime != null && mime.startsWith("image/");
        if (isPdf) {
            importPdfKnowledge(name, uri);
            return;
        }
        if (isImage) {
            importPhotoKnowledge(name, uri);
            return;
        }
        boolean looksText = mime != null && mime.startsWith("text/");
        if (!looksText) {
            popup("That file cannot be added",
                "Knowledge files are text, PDFs, or photos, and "
                + "this file is none of those. Nothing was added.");
            return;
        }
        String text;
        try {
            InputStream in = getContentResolver().openInputStream(uri);
            if (in == null) {
                popup("The file could not be read",
                    "Nothing was added.");
                return;
            }
            try {
                ByteArrayOutputStream buf = new ByteArrayOutputStream();
                byte[] chunk = new byte[8192];
                int n;
                while ((n = in.read(chunk)) > 0) {
                    buf.write(chunk, 0, n);
                    if (buf.size() > 512_000) {
                        popup("That file is too large",
                            "A knowledge file can hold at most "
                            + "32,000 characters. Nothing was added.");
                        return;
                    }
                }
                text = new String(buf.toByteArray(),
                    StandardCharsets.UTF_8);
            } finally {
                in.close();
            }
        } catch (Throwable t) {
            Core.nativeDiag("pals: knowledge file read failed: "
                + t.getClass().getSimpleName());
            popup("The file could not be read", "Nothing was added.");
            return;
        }
        if (text.startsWith("\uFEFF")) text = text.substring(1);
        addKnowledge(name, text);
    }

    /** The documents import byte cap from the live
     *  settings, through the documents config wire. The
     *  fallback is the settings default, mirrored here
     *  only so the read has a bound when the wire
     *  cannot answer; the core enforces the real cap. */
    private long documentsImportCapBytes() {
        try {
            JSONObject cfg = new JSONObject(
                Core.nativeDocumentsConfigJson());
            long cap = cfg.optLong("importMaxBytes", 0);
            if (cap > 0) return cap;
        } catch (Throwable ignored) {}
        return 26_214_400L;
    }

    /** Read a picked file's bytes, stopping at the cap.
     *  Returns null when the file is over the cap or
     *  cannot be read; the caller shows the popup. */
    private byte[] readPickedBytes(Uri uri, long capBytes) {
        try {
            InputStream in = getContentResolver().openInputStream(uri);
            if (in == null) return null;
            try {
                ByteArrayOutputStream buf = new ByteArrayOutputStream();
                byte[] chunk = new byte[8192];
                int n;
                while ((n = in.read(chunk)) > 0) {
                    buf.write(chunk, 0, n);
                    if (buf.size() > capBytes) return null;
                }
                return buf.toByteArray();
            } finally {
                in.close();
            }
        } catch (Throwable t) {
            Core.nativeDiag("pals: knowledge file read failed: "
                + t.getClass().getSimpleName());
            return null;
        }
    }

    /** Import a picked PDF through the documents
     *  module, on a background thread: extraction and
     *  OCR can take a while. The models directory
     *  rides when the OCR models are on the phone;
     *  when they are not, provisioning is kicked so
     *  the next try has them. */
    private void importPdfKnowledge(final String name, Uri uri) {
        final long cap = documentsImportCapBytes();
        final byte[] bytes = readPickedBytes(uri, cap);
        if (bytes == null) {
            popup("That file could not be added",
                "The file is over the import cap of " + cap
                + " bytes (documents_import_max_bytes), or it "
                + "could not be read. Nothing was added.");
            return;
        }
        final boolean modelsReady = OcrModels.isReady(this);
        final String modelsDir = OcrModels.readyDirPath(this);
        if (!modelsReady) OcrModels.ensureAsync(this);
        popup("Reading the PDF",
            "Reading " + name + " now. A scanned document can "
            + "take a little while; the file is added when the "
            + "reading finishes.");
        new Thread(() -> {
            String answer = Core.nativeExtractDocumentText(
                bytes, null, modelsDir);
            runOnUiThread(() -> {
                if (isFinishing()) return;
                try {
                    JSONObject o = new JSONObject(answer);
                    if (!o.optBoolean("ok", false)) {
                        popup("That file could not be read",
                            o.optString("reason",
                                "The documents module refused it.")
                            + " Nothing was added.");
                        return;
                    }
                    String text = o.optString("text", "");
                    if (text.trim().isEmpty()) {
                        String cls = o.optString("class", "");
                        if (!modelsReady
                                && ("scanned".equals(cls)
                                    || "image_based".equals(cls))) {
                            popup("This document is a scan",
                                "Its pages are pictures, and the "
                                + "reading models for scans are "
                                + "still downloading in the "
                                + "background. Add the file again "
                                + "in a little while. Nothing was "
                                + "added.");
                        } else {
                            popup("That file has no readable text",
                                "No text could be read from this "
                                + "file. Nothing was added.");
                        }
                        return;
                    }
                    addKnowledge(name, text);
                } catch (Throwable t) {
                    Core.nativeDiag("pals: PDF import answer failed: "
                        + t.getClass().getSimpleName());
                    popup("That file could not be read",
                        "Nothing was added.");
                }
            });
        }, "knowledge-pdf").start();
    }

    /** Import a picked photo through OCR, on a
     *  background thread. A photo has no text layer,
     *  so without the models on the phone there is
     *  nothing to fall back on: provisioning is kicked
     *  and the refusal says so plainly. */
    private void importPhotoKnowledge(final String name, Uri uri) {
        if (!OcrModels.isReady(this)) {
            OcrModels.ensureAsync(this);
            popup("This photo cannot be read yet",
                "Photos are read with the OCR models, and those "
                + "are still downloading in the background. "
                + "Add the photo again in a little while. "
                + "Nothing was added.");
            return;
        }
        final long cap = documentsImportCapBytes();
        final byte[] bytes = readPickedBytes(uri, cap);
        if (bytes == null) {
            popup("That file could not be added",
                "The file is over the import cap of " + cap
                + " bytes (documents_import_max_bytes), or it "
                + "could not be read. Nothing was added.");
            return;
        }
        final String modelsDir = OcrModels.readyDirPath(this);
        popup("Reading the photo",
            "Reading " + name + " now. This can take a little "
            + "while; the file is added when the reading "
            + "finishes.");
        new Thread(() -> {
            String answer = Core.nativeOcrImage(bytes, modelsDir);
            runOnUiThread(() -> {
                if (isFinishing()) return;
                try {
                    JSONObject o = new JSONObject(answer);
                    if (!o.optBoolean("ok", false)) {
                        popup("That photo could not be read",
                            o.optString("reason",
                                "The documents module refused it.")
                            + " Nothing was added.");
                        return;
                    }
                    String text = o.optString("text", "");
                    if (text.trim().isEmpty()) {
                        popup("That photo has no readable text",
                            "No text could be read from this "
                            + "photo. Nothing was added.");
                        return;
                    }
                    addKnowledge(name, text);
                } catch (Throwable t) {
                    Core.nativeDiag("pals: photo import answer failed: "
                        + t.getClass().getSimpleName());
                    popup("That photo could not be read",
                        "Nothing was added.");
                }
            });
        }, "knowledge-photo").start();
    }

    private String displayName(Uri uri) {
        try {
            Cursor c = getContentResolver().query(uri,
                new String[]{OpenableColumns.DISPLAY_NAME},
                null, null, null);
            if (c != null) {
                try {
                    if (c.moveToFirst()) {
                        String name = c.getString(0);
                        if (name != null && !name.isEmpty()) {
                            return name;
                        }
                    }
                } finally {
                    c.close();
                }
            }
        } catch (Throwable ignored) {}
        return "knowledge.txt";
    }

    /** Add one knowledge file, enforcing the count, per file,
     *  and total caps with plain popups. */
    private void addKnowledge(String name, String text) {
        if (knowledge.size() >= MAX_KNOWLEDGE_FILES) {
            popup("Knowledge is full",
                "This Pro already holds eight knowledge files. "
                + "Remove one before adding another.");
            return;
        }
        if (text == null || text.trim().isEmpty()) {
            popup("That file has no text",
                "An empty knowledge file cannot be added.");
            return;
        }
        if (text.length() > MAX_KNOWLEDGE_FILE_CHARS) {
            popup("That file is too large",
                "A knowledge file can hold at most 32,000 "
                + "characters. This one has " + text.length()
                + ". Nothing was added.");
            return;
        }
        int total = text.length();
        for (Pals.KnowledgeFile k : knowledge) total += k.text.length();
        if (total > MAX_KNOWLEDGE_TOTAL_CHARS) {
            popup("Knowledge is over its limit",
                "Knowledge across a Pro can hold at most 96,000 "
                + "characters. Adding this file would take it "
                + "past that. Nothing was added.");
            return;
        }
        knowledge.add(new Pals.KnowledgeFile(
            UUID.randomUUID().toString(), name, text));
        rebuildKnowledge();
    }

    // Skills

    private void rebuildSkills() {
        if (skillsHost == null) return;
        skillsHost.removeAllViews();
        if (skills.isEmpty()) {
            TextView none = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_MUTED, false);
            none.setText("No skill snapshots yet.");
            skillsHost.addView(none);
            return;
        }
        for (final Pals.SkillSnap s : skills) {
            LinearLayout row = new LinearLayout(this);
            row.setOrientation(LinearLayout.HORIZONTAL);
            TextView label = UiTheme.text(this, UiTheme.TEXT_SMALL,
                UiTheme.COLOR_TEXT, false);
            label.setText(s.name + " (" + s.content.length()
                + " characters)");
            label.setLayoutParams(new LinearLayout.LayoutParams(0,
                LinearLayout.LayoutParams.WRAP_CONTENT, 1f));
            row.addView(label);
            Button remove = UiTheme.secondaryButton(this, "Remove");
            remove.setOnClickListener(v -> {
                skills.remove(s);
                rebuildSkills();
            });
            row.addView(remove);
            skillsHost.addView(withGap(row));
        }
    }

    /** The picker lists the playbooks the Skills screen lists,
     *  read from the same catalog native it uses. Picking one
     *  snapshots its name and instruction text into the Pal. */
    private void chooseSkill() {
        if (skills.size() >= MAX_SKILLS) {
            popup("Skills are full",
                "This Pro already holds six skill snapshots. "
                + "Remove one before adding another.");
            return;
        }
        final List<String> names = new ArrayList<>();
        final List<String> lines = new ArrayList<>();
        try {
            String json = Core.nativeSkillsCatalogJson();
            JSONObject catalog = json == null || json.isEmpty()
                ? null : new JSONObject(json);
            JSONArray rows = catalog == null
                ? null : catalog.optJSONArray("skills");
            if (rows != null) {
                for (int i = 0; i < rows.length(); i++) {
                    JSONObject row = rows.optJSONObject(i);
                    if (row == null) continue;
                    String name = row.optString("name", "");
                    if (name.isEmpty()) continue;
                    if (hasSkill(name)) continue;
                    names.add(name);
                    String desc = row.optString("description", "");
                    lines.add(desc.isEmpty()
                        ? name : name + ": " + desc);
                }
            }
        } catch (Throwable t) {
            Core.nativeDiag("pals: skill catalog read failed: "
                + t.getClass().getSimpleName());
        }
        if (names.isEmpty()) {
            popup("No skills to add",
                "No playbook could be listed, or every listed "
                + "one is already on this Pro.");
            return;
        }
        new AlertDialog.Builder(this)
            .setTitle("Add a skill")
            .setItems(lines.toArray(new String[0]), (d, which) ->
                snapshotSkill(names.get(which)))
            .setNegativeButton("Cancel", null)
            .show();
    }

    private boolean hasSkill(String name) {
        for (Pals.SkillSnap s : skills) {
            if (name.equals(s.name)) return true;
        }
        return false;
    }

    /** Copy one playbook's instruction text into the Pal. The
     *  core has no view-one-playbook text call, so the text is
     *  read out of the prepare seam the chat runner uses: a
     *  prepare call naming the playbook loads it whole into
     *  the answer block when it matches, and the snapshot is
     *  that playbook's section of the block. */
    private void snapshotSkill(String name) {
        String content = skillContent(name);
        if (content == null || content.trim().isEmpty()) {
            popup("That skill could not be read",
                "Its text did not come back from the core, so "
                + "no snapshot was taken. Skills that are "
                + "waiting for approval cannot be snapshotted.");
            return;
        }
        if (content.length() > MAX_SKILL_CHARS) {
            popup("That skill is too large",
                "A skill snapshot can hold at most 8,000 "
                + "characters. This one has " + content.length()
                + ". Nothing was added.");
            return;
        }
        int total = content.length();
        for (Pals.SkillSnap s : skills) total += s.content.length();
        if (total > MAX_SKILL_TOTAL_CHARS) {
            popup("Skills are over their limit",
                "Skill snapshots across a Pro can hold at most "
                + "24,000 characters. Adding this one would "
                + "take it past that. Nothing was added.");
            return;
        }
        skills.add(new Pals.SkillSnap(name, content));
        rebuildSkills();
    }

    private String skillContent(String name) {
        String[] brainClasses = {"local", "remote"};
        for (String brainClass : brainClasses) {
            try {
                String json = Core.nativeSkillsPrepareJson(
                    "", name, brainClass);
                if (json == null || json.isEmpty()) continue;
                JSONObject prepared = new JSONObject(json);
                JSONArray loaded = prepared.optJSONArray("names");
                boolean named = false;
                if (loaded != null) {
                    for (int i = 0; i < loaded.length(); i++) {
                        if (name.equals(loaded.optString(i, ""))) {
                            named = true;
                            break;
                        }
                    }
                }
                if (!named) continue;
                String block = prepared.optString("block", "");
                String marker = "## " + name + "\n";
                int start = block.indexOf(marker);
                if (start < 0) continue;
                start += marker.length();
                int next = block.indexOf("\n\n## ", start);
                String content = next < 0
                    ? block.substring(start)
                    : block.substring(start, next);
                if (!content.trim().isEmpty()) return content;
            } catch (Throwable t) {
                Core.nativeDiag("pals: skill read failed for "
                    + name + ": " + t.getClass().getSimpleName());
            }
        }
        return null;
    }

    // Save

    private void save() {
        String name = nameInput.getText() == null
            ? "" : nameInput.getText().toString().trim();
        if (name.isEmpty()) {
            popup("A Pro needs a name",
                "Give this Pro a name before saving, so you can "
                + "pick it out in the list.");
            return;
        }
        if (name.length() > 60) {
            popup("That name is too long",
                "A Pro name can be at most 60 characters.");
            return;
        }
        String description = descriptionInput.getText() == null
            ? "" : descriptionInput.getText().toString();
        if (description.length() > 240) {
            popup("That description is too long",
                "A description can be at most 240 characters.");
            return;
        }
        String systemPrompt = promptInput.getText() == null
            ? "" : promptInput.getText().toString();
        if (systemPrompt.length() > 8_000) {
            popup("Those instructions are too long",
                "Instructions can be at most 8,000 characters.");
            return;
        }
        String examples = examplesInput.getText() == null
            ? "" : examplesInput.getText().toString();
        if (examples.length() > MAX_EXAMPLES_CHARS) {
            popup("Those examples are too long",
                "Examples can be at most 16,000 characters.");
            return;
        }
        String persona = personaInput.getText() == null
            ? "" : personaInput.getText().toString();
        if (persona.length() > 2_000) {
            popup("That persona is too long",
                "A persona can be at most 2,000 characters.");
            return;
        }
        String habits = habitsInput.getText() == null
            ? "" : habitsInput.getText().toString();
        if (habits.length() > MAX_THINKING_HABITS_CHARS) {
            popup("Those thinking habits are too long",
                "Thinking habits can be at most 2,000 "
                + "characters.");
            return;
        }
        List<String> starters = new ArrayList<>();
        String startersText = startersInput.getText() == null
            ? "" : startersInput.getText().toString();
        for (String line : startersText.split("\n")) {
            String s = line.trim();
            if (!s.isEmpty()) starters.add(s);
        }
        if (starters.size() > 4) {
            popup("Too many starters",
                "A Pro can carry at most four starters.");
            return;
        }
        for (String s : starters) {
            if (s.length() > 200) {
                popup("A starter is too long",
                    "Each starter can be at most 200 characters.");
                return;
            }
        }
        Pals.Pal pal = new Pals.Pal();
        pal.id = editingId;
        pal.name = name;
        pal.avatar = avatar;
        pal.description = description;
        pal.providerId = brainProviderId;
        pal.modelId = brainModelId;
        pal.systemPrompt = systemPrompt;
        pal.persona = persona;
        pal.examples = examples;
        pal.thinkingHabits = habits;
        pal.starters.addAll(starters);
        pal.thinking = thinking;
        pal.thinkingCustom.putAll(thinkingCustom);
        pal.toolSet = toolSetToSave();
        pal.strictness = strictness;
        // The holder starts with the default capabilities, so
        // the switch states replace them, never merge with them.
        pal.capabilities.clear();
        pal.capabilities.addAll(selectedCapabilities());
        pal.memoryMode = selectedMemoryMode();
        pal.sharedHistory = sharedHistorySwitch != null
            && sharedHistorySwitch.isChecked();
        pal.knowledge.addAll(knowledge);
        pal.skills.addAll(skills);
        pal.skillAccessMode = skillAccessMode;
        pal.skillAccessChosen.addAll(parseSkillAccessChosen());
        pal.updatedAt = System.currentTimeMillis();
        if (Pals.saveUserPal(this, pal)) {
            Core.nativeDiag("pals: saved Pal " + pal.id);
            finish();
        } else {
            popup("The Pro could not be saved",
                "The core refused the save. The reason is in "
                + "the diagnostic log.");
        }
    }

    private void refreshSkillAccessButton() {
        if (skillAccessButton == null) return;
        skillAccessButton.setText(Pals.SKILL_ACCESS_LIBRARY.equals(
            skillAccessMode)
            ? "Library access: whole library (tap for chosen set)"
            : "Library access: chosen set (tap for whole library)");
    }

    /** The chosen set from the text field: one ref per
     *  line, "name | source"; a line with no separator
     *  names a built-in skill. Blank lines are skipped. */
    private List<Pals.SkillRef> parseSkillAccessChosen() {
        List<Pals.SkillRef> out = new ArrayList<>();
        if (skillAccessInput == null
                || skillAccessInput.getText() == null) {
            return out;
        }
        for (String line : skillAccessInput.getText()
                .toString().split("\n")) {
            String trimmed = line.trim();
            if (trimmed.isEmpty()) continue;
            String[] parts = trimmed.split("\\|", 2);
            String name = parts[0].trim();
            String source = parts.length > 1
                ? parts[1].trim() : "built_in";
            if (!name.isEmpty()) {
                out.add(new Pals.SkillRef(name, source));
            }
        }
        return out;
    }

    private List<String> selectedCapabilities() {
        List<String> out = new ArrayList<>();
        for (int i = 0; i < capabilitySwitches.size(); i++) {
            if (capabilitySwitches.get(i).isChecked()) {
                out.add(Pals.CAPABILITIES[i]);
            }
        }
        return out;
    }

    private String selectedMemoryMode() {
        if (memoryGroup == null) return "private";
        int checked = memoryGroup.getCheckedRadioButtonId();
        for (int i = 0; i < memoryGroup.getChildCount(); i++) {
            View child = memoryGroup.getChildAt(i);
            if (child.getId() == checked
                    && i < Pals.MEMORY_MODES.length) {
                return Pals.MEMORY_MODES[i];
            }
        }
        return "private";
    }

    /**
     * The tool set value a save writes. Save rule (see the
     * class doc): the explicit comma-joined list of checked
     * family ids, with the unknown ids the stored value named
     * kept after them so they survive the save, or "none"
     * when that list is empty. The editor never writes "all".
     */
    private String toolSetToSave() {
        List<String> ids = new ArrayList<>();
        for (int i = 0; i < toolBoxes.size(); i++) {
            if (toolBoxes.get(i).isChecked()) {
                ids.add(toolBoxIds.get(i));
            }
        }
        for (String id : unknownToolIds) {
            if (!ids.contains(id)) ids.add(id);
        }
        return ids.isEmpty() ? Pals.TOOL_SET_NONE
            : String.join(",", ids);
    }

    private void popup(String title, String message) {
        new AlertDialog.Builder(this)
            .setTitle(title)
            .setMessage(message)
            .setPositiveButton("OK", null)
            .show();
    }

    private TextView fieldLabel(String label) {
        TextView t = UiTheme.text(this, UiTheme.TEXT_SMALL,
            UiTheme.COLOR_MUTED, true);
        t.setText(label);
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        t.setLayoutParams(lp);
        return t;
    }

    private EditText field(String hint) {
        EditText input = new EditText(this);
        input.setBackground(UiTheme.roundedEdge(this,
            UiTheme.COLOR_SURFACE, UiTheme.COLOR_EDGE,
            UiTheme.RADIUS_INPUT, false));
        input.setTextColor(UiTheme.COLOR_TEXT);
        input.setHintTextColor(UiTheme.COLOR_MUTED);
        input.setHint(hint);
        input.setSingleLine(true);
        input.setTextSize(UiTheme.TEXT_BODY);
        int h = UiTheme.dp(this, UiTheme.PAD_CARD);
        int v = UiTheme.dp(this, UiTheme.GAP);
        input.setPadding(h, v, h, v);
        return input;
    }

    private View withGap(View v) {
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT);
        lp.topMargin = UiTheme.dp(this, UiTheme.GAP);
        v.setLayoutParams(lp);
        return v;
    }

    private static int clampRung(int rung) {
        if (rung < 0) return 0;
        if (rung >= UiSettings.RUNG_NAMES.length) {
            return UiSettings.RUNG_NAMES.length - 1;
        }
        return rung;
    }

    private static String orEmpty(String s) {
        return s == null ? "" : s;
    }
}
