package net.itak.phoneagent;

import android.app.Activity;
import android.content.Context;
import android.content.Intent;

import java.util.ArrayList;
import java.util.List;

/**
 * One settings search destination (KG40, 0.36.96): where a
 * search result lands. Ported in shape from the original's
 * SettingsSearchEntry: a result names its page, and a
 * result for one control inside a page also names the
 * anchor, the visible label of that control, and the
 * within list, the titles of the sections holding it,
 * outermost first.
 *
 * The anchor is the same string the control itself
 * renders (the original's rule, carried by its
 * text-matched anchor overload), so an entry and the
 * control it points at cannot drift apart: rename the
 * label in the page and the entry built from that label
 * renames with it. Entries are built where the rows they
 * describe are built (SettingsActivity's sections, the
 * tool sheets the core hands over, VoiceActivity's own
 * entry list beside its cards); this class only carries
 * them and resolves a page key to its Activity, the one
 * place page keys resolve.
 */
public final class SettingsDestination {

    /** Intent extra: the page key the landing opens. */
    public static final String EXTRA_PAGE = "settings_page";
    /** Intent extra: the anchor label to land on, or empty
     *  for a page level landing. */
    public static final String EXTRA_ANCHOR = "settings_anchor";
    /** Intent extra: the within section labels, joined by
     *  {@link #WITHIN_SEP}. */
    public static final String EXTRA_WITHIN = "settings_within";
    /** Separator for the within list in the intent extra.
     *  Section titles in this app never contain it. */
    public static final String WITHIN_SEP = "\u001f";

    /** Page keys, one per settings destination page. */
    public static final String PAGE_TOOLS = "tools";
    public static final String PAGE_VOICE = "voice";
    public static final String PAGE_MODELS = "models";
    public static final String PAGE_ONBOARDING = "onboarding";
    public static final String PAGE_PALS = "pals";
    public static final String PAGE_PERCEPTION = "perception";
    public static final String PAGE_HANDS = "hands";
    public static final String PAGE_MEMORY = "memory";
    public static final String PAGE_WORKSPACE_CONFIG = "workspace_config";
    public static final String PAGE_SKILLS = "skills";
    public static final String PAGE_APPROVALS = "approvals";
    public static final String PAGE_GITHUB = "github";
    public static final String PAGE_GITLAB = "gitlab";
    public static final String PAGE_FORGEJO = "forgejo";
    public static final String PAGE_BITBUCKET = "bitbucket";
    public static final String PAGE_AZURE = "azure";
    public static final String PAGE_SOURCEHUT = "sourcehut";
    public static final String PAGE_CUSTOM_SECTION = "custom_section";
    public static final String PAGE_SLOT = "slot";
    public static final String PAGE_GUIDE = "guide";

    /** What the result row shows as its title. */
    public final String title;
    /** What the result row shows under the title: the
     *  entry's own subtitle for a page entry, the path
     *  (page title, then within titles) for a control
     *  entry, like the original's result path. */
    public final String subtitle;
    /** The page this result opens. */
    public final String page;
    /** The page's own display title, for the path. */
    public final String pageTitle;
    /** The anchor label, or null for a page entry. */
    public final String anchor;
    /** Section titles holding the anchor, outermost first;
     *  empty for a page entry. */
    public final List<String> within;
    /** True for a page entry, false for a control entry.
     *  A control entry ranks above its page, as in the
     *  original. */
    public final boolean primary;
    /** Slot payload, only for {@link #PAGE_SLOT} entries:
     *  the slot's title, phase, and body, in that order. */
    public final String[] slot;
    /** Custom section id, only for
     *  {@link #PAGE_CUSTOM_SECTION} entries. */
    public final String customId;
    /** The row's own open action, for page entries built
     *  from a Settings row whose tap does more than open a
     *  page (a slot with its own phase text, an update
     *  check). Null for control entries and for page
     *  entries that open by page key. */
    public final Runnable action;

    private SettingsDestination(String title, String subtitle,
            String page, String pageTitle, String anchor,
            List<String> within, boolean primary,
            String[] slot, String customId, Runnable action) {
        this.title = title;
        this.subtitle = subtitle;
        this.page = page;
        this.pageTitle = pageTitle;
        this.anchor = anchor;
        this.within = within;
        this.primary = primary;
        this.slot = slot;
        this.customId = customId;
        this.action = action;
    }

    /** A page entry: the result opens the page at its top. */
    public static SettingsDestination pageEntry(String title,
            String subtitle, String page, String pageTitle) {
        return new SettingsDestination(title, subtitle, page,
            pageTitle, null, new ArrayList<>(), true, null, null,
            null);
    }

    /** A page entry whose tap runs the row's own action. */
    public static SettingsDestination actionEntry(String title,
            String subtitle, String page, String pageTitle,
            Runnable action) {
        return new SettingsDestination(title, subtitle, page,
            pageTitle, null, new ArrayList<>(), true, null, null,
            action);
    }

    /** A page entry that opens a slot page. */
    public static SettingsDestination slotEntry(String title,
            String subtitle, String phase, String body) {
        return new SettingsDestination(title, subtitle, PAGE_SLOT,
            title, null, new ArrayList<>(), true,
            new String[]{title, phase, body}, null, null);
    }

    /** A page entry that opens one custom section. */
    public static SettingsDestination customEntry(String title,
            String subtitle, String id) {
        return new SettingsDestination(title, subtitle,
            PAGE_CUSTOM_SECTION, title, null, new ArrayList<>(),
            true, null, id, null);
    }

    /** A control entry: the result opens the page, expands
     *  the sections in {@code within}, scrolls to the
     *  control labelled {@code anchor}, and highlights it. */
    public static SettingsDestination controlEntry(String title,
            String description, String page, String pageTitle,
            String anchor, List<String> within) {
        List<String> path = new ArrayList<>();
        path.add(pageTitle);
        path.addAll(within);
        StringBuilder sb = new StringBuilder();
        for (int i = 0; i < path.size(); i++) {
            if (i > 0) sb.append(" \u203a ");
            sb.append(path.get(i));
        }
        if (description != null && !description.isEmpty()) {
            sb.append(" \u00b7 ").append(description);
        }
        return new SettingsDestination(title, sb.toString(), page,
            pageTitle, anchor, new ArrayList<>(within), false,
            null, null, null);
    }

    /** Whether this entry matches a trimmed query, over
     *  its title, its subtitle, its page title, and its
     *  within labels. Case-insensitive substring, the
     *  settings list's own match shape. */
    public boolean matches(String query) {
        if (query.isEmpty()) return true;
        String q = query.toLowerCase(java.util.Locale.US);
        if (title.toLowerCase(java.util.Locale.US).contains(q)) {
            return true;
        }
        if (subtitle.toLowerCase(java.util.Locale.US).contains(q)) {
            return true;
        }
        if (pageTitle.toLowerCase(java.util.Locale.US).contains(q)) {
            return true;
        }
        for (String w : within) {
            if (w.toLowerCase(java.util.Locale.US).contains(q)) {
                return true;
            }
        }
        return false;
    }

    /** The Activity class for a page key, or null when the
     *  key names no page this build knows. */
    public static Class<? extends Activity> activityFor(String page) {
        if (page == null) return null;
        switch (page) {
            case PAGE_TOOLS: return ToolsActivity.class;
            case PAGE_VOICE: return VoiceActivity.class;
            case PAGE_MODELS: return ModelsProvidersActivity.class;
            case PAGE_ONBOARDING: return OnboardingActivity.class;
            case PAGE_PALS: return PalsActivity.class;
            case PAGE_PERCEPTION: return PerceptionActivity.class;
            case PAGE_HANDS: return HandsActivity.class;
            case PAGE_MEMORY: return MemoryActivity.class;
            case PAGE_WORKSPACE_CONFIG:
                return WorkspaceConfigActivity.class;
            case PAGE_SKILLS: return SkillsActivity.class;
            case PAGE_APPROVALS: return ApprovalsActivity.class;
            case PAGE_GITHUB: return GithubActivity.class;
            case PAGE_GITLAB: return GitlabActivity.class;
            case PAGE_FORGEJO: return ForgejoActivity.class;
            case PAGE_BITBUCKET: return BitbucketActivity.class;
            case PAGE_AZURE: return AzureActivity.class;
            case PAGE_SOURCEHUT: return SourcehutActivity.class;
            case PAGE_GUIDE: return GuideActivity.class;
            default: return null;
        }
    }

    /** Open this destination: its page, with the anchor
     *  and within extras the landing reads. Slot and custom
     *  section entries open through their own doors, with
     *  the same extras riding along. */
    public void open(Context ctx) {
        if (action != null) {
            action.run();
            return;
        }
        if (PAGE_SLOT.equals(page) && slot != null) {
            SlotActivity.open(ctx, slot[0], slot[1], slot[2]);
            return;
        }
        if (PAGE_CUSTOM_SECTION.equals(page) && customId != null) {
            CustomSectionActivity.open(ctx, customId);
            return;
        }
        Class<? extends Activity> cls = activityFor(page);
        if (cls == null) {
            Core.nativeDiag("settings search: open refused, "
                + "unknown page key");
            return;
        }
        Intent i = new Intent(ctx, cls);
        i.putExtra(EXTRA_PAGE, page);
        if (anchor != null && !anchor.isEmpty()) {
            i.putExtra(EXTRA_ANCHOR, anchor);
        }
        if (!within.isEmpty()) {
            i.putExtra(EXTRA_WITHIN,
                String.join(WITHIN_SEP, within));
        }
        if (PAGE_ONBOARDING.equals(page)) {
            i.putExtra(OnboardingActivity.EXTRA_PICK_ONLY, true);
        }
        ctx.startActivity(i);
    }

    /** The anchor a landing intent carries, or null. */
    public static String anchorOf(Intent intent) {
        if (intent == null) return null;
        String a = intent.getStringExtra(EXTRA_ANCHOR);
        return a == null || a.isEmpty() ? null : a;
    }

    /** The within list a landing intent carries. */
    public static List<String> withinOf(Intent intent) {
        List<String> out = new ArrayList<>();
        if (intent == null) return out;
        String w = intent.getStringExtra(EXTRA_WITHIN);
        if (w == null || w.isEmpty()) return out;
        for (String part : w.split(WITHIN_SEP)) {
            if (!part.isEmpty()) out.add(part);
        }
        return out;
    }
}
