package net.itak.phoneagent;

import android.app.Activity;
import android.app.AlertDialog;
import android.content.Intent;
import android.widget.EditText;
import android.widget.Toast;

import java.util.ArrayList;
import java.util.List;

/**
 * The Discover surface's routing (0.36.150). Every
 * plus, row tap, and overflow item lands on a flow
 * that already exists: a forge's own sign-in screen,
 * the Add provider sheet's connect form for that
 * catalog name, a saved provider's edit form, the
 * ChatGPT accounts screen, the MCP screen, the
 * Telegram screen, the Providers screen for the
 * built-in pool, the Skills screen for a skill, and
 * the one skill store for installs. This class holds
 * no state and builds no new machinery; it only
 * routes, then asks the surface to re-read its state.
 */
public final class DiscoverActions {
    private DiscoverActions() {}

    private static void pulse(String event) {
        try { Core.nativePulse(event); } catch (Throwable ignored) { }
    }

    private static void open(Activity act, Class<?> target) {
        if (target == null) return;
        act.startActivity(new Intent(act, target));
    }

    // ---- Row taps and pluses ----

    /** The row tap: an addable row does what its plus
     *  does; a connected or installed row opens its
     *  management screen. */
    public static void onRowTap(Activity act, DiscoverCatalog.Entry e,
                                DiscoverState.ForgeRoutes routes,
                                Runnable refresh) {
        if (e.state == DiscoverCatalog.STATE_ADD) {
            onPlus(act, e, routes, refresh);
        } else {
            onManage(act, e, routes, refresh);
        }
    }

    /** The plus: open the entry's real connect or
     *  install flow. */
    public static void onPlus(final Activity act, DiscoverCatalog.Entry e,
                              DiscoverState.ForgeRoutes routes,
                              final Runnable refresh) {
        pulse("discover_connect_opened");
        switch (e.kind) {
            case DiscoverCatalog.KIND_FORGE:
                open(act, routes == null ? null
                    : routes.targetByName.get(e.targetKey));
                break;
            case DiscoverCatalog.KIND_PROVIDER:
                AddProviderSheet.showForName(act, e.name, refresh);
                break;
            case DiscoverCatalog.KIND_CHATGPT:
                open(act, ChatGptActivity.class);
                break;
            case DiscoverCatalog.KIND_MCP:
                open(act, McpActivity.class);
                break;
            case DiscoverCatalog.KIND_TELEGRAM:
                open(act, TelegramActivity.class);
                break;
            case DiscoverCatalog.KIND_BUILTIN:
                open(act, ProvidersActivity.class);
                break;
            case DiscoverCatalog.KIND_LISTING:
                DiscoverSkillStore.install(act, e, refresh);
                break;
            default:
                break;
        }
    }

    /** The management door for a connected or installed
     *  row: the screen that already manages it. */
    public static void onManage(Activity act, DiscoverCatalog.Entry e,
                                DiscoverState.ForgeRoutes routes,
                                Runnable refresh) {
        switch (e.kind) {
            case DiscoverCatalog.KIND_FORGE:
                open(act, routes == null ? null
                    : routes.targetByName.get(e.targetKey));
                break;
            case DiscoverCatalog.KIND_PROVIDER: {
                ProviderStore.Record rec =
                    e.recordId == null || e.recordId.isEmpty()
                        ? null : ProviderStore.get(act, e.recordId);
                if (rec != null) {
                    AddProviderSheet.showEdit(act, rec, refresh);
                } else if (refresh != null) {
                    refresh.run();
                }
                break;
            }
            case DiscoverCatalog.KIND_CHATGPT:
                open(act, ChatGptActivity.class);
                break;
            case DiscoverCatalog.KIND_MCP:
                open(act, McpActivity.class);
                break;
            case DiscoverCatalog.KIND_TELEGRAM:
                open(act, TelegramActivity.class);
                break;
            case DiscoverCatalog.KIND_BUILTIN:
                open(act, ProvidersActivity.class);
                break;
            case DiscoverCatalog.KIND_SKILL:
            case DiscoverCatalog.KIND_LISTING:
                open(act, SkillsActivity.class);
                break;
            default:
                break;
        }
    }

    // ---- Overflow menus ----

    /** The Installed connector menu: Manage, and
     *  Disconnect where the surface can carry it. For
     *  a saved provider, Disconnect removes the saved
     *  record with the same steps the provider form's
     *  Delete takes. For the account doors (forges,
     *  ChatGPT, MCP, Telegram), the disconnect lives
     *  on the owning screen, so the item opens it. The
     *  built-in pool cannot be disconnected, only
     *  managed, so its menu is Manage alone. */
    public static void onConnectorOverflow(final Activity act,
                                           final DiscoverCatalog.Entry e,
                                           final DiscoverState.ForgeRoutes routes,
                                           final Runnable refresh) {
        List<String> items = new ArrayList<>();
        items.add("Manage");
        if (e.kind != DiscoverCatalog.KIND_BUILTIN) {
            items.add("Disconnect");
        }
        new AlertDialog.Builder(act)
            .setTitle(e.name)
            .setItems(items.toArray(new String[0]), (d, which) -> {
                String pick = items.get(which);
                if ("Manage".equals(pick)) {
                    onManage(act, e, routes, refresh);
                } else if ("Disconnect".equals(pick)) {
                    if (e.kind == DiscoverCatalog.KIND_PROVIDER
                        && e.recordId != null && !e.recordId.isEmpty()) {
                        confirmDisconnectProvider(act, e, refresh);
                    } else {
                        onManage(act, e, routes, refresh);
                    }
                }
            })
            .show();
    }

    private static void confirmDisconnectProvider(
            final Activity act, final DiscoverCatalog.Entry e,
            final Runnable refresh) {
        new AlertDialog.Builder(act)
            .setTitle("Disconnect " + e.name)
            .setMessage("This removes the saved provider, its "
                + "key, custom headers, and proxy, the same "
                + "as deleting it on the Providers screen.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Disconnect", (d, w) -> {
                String id = e.recordId;
                ProviderStore.delete(act, id);
                KeyPoolStore.removeAll(act, id);
                KeyVault.remove(act, id);
                ProviderHeaders.remove(act, id);
                ProviderProxy.remove(act, id);
                if (id.equals(ProviderStore.activeId(act))) {
                    ProviderStore.clearActive(act);
                }
                try {
                    Core.nativeDiag("discover: disconnected provider " + id);
                } catch (Throwable ignored) { }
                pulse("discover_disconnected");
                if (refresh != null) refresh.run();
            })
            .show();
    }

    /** The Installed skill menu: the management
     *  actions the Skills screen itself carries. Open
     *  goes to that screen; Turn on and Turn off call
     *  the same enabled switch; Remove appears only
     *  for the user's own skills, the ones the store
     *  can remove. */
    public static void onSkillOverflow(final Activity act,
                                       final DiscoverCatalog.Entry e,
                                       final Runnable refresh) {
        List<String> items = new ArrayList<>();
        items.add("Open");
        items.add(e.enabled ? "Turn off" : "Turn on");
        if ("user".equals(e.source)) items.add("Remove");
        new AlertDialog.Builder(act)
            .setTitle(e.name)
            .setItems(items.toArray(new String[0]), (d, which) -> {
                String pick = items.get(which);
                if ("Open".equals(pick)) {
                    open(act, SkillsActivity.class);
                } else if ("Turn off".equals(pick)
                        || "Turn on".equals(pick)) {
                    try {
                        Core.nativeSkillsSetSkillEnabled(
                            e.name, !e.enabled);
                    } catch (Throwable ignored) { }
                    if (refresh != null) refresh.run();
                } else if ("Remove".equals(pick)) {
                    confirmRemoveSkill(act, e, refresh);
                }
            })
            .show();
    }

    private static void confirmRemoveSkill(final Activity act,
                                           final DiscoverCatalog.Entry e,
                                           final Runnable refresh) {
        new AlertDialog.Builder(act)
            .setTitle("Remove " + e.name)
            .setMessage("Remove this skill from your library? "
                + "This cannot be undone.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Remove", (d, w) -> {
                try {
                    Core.nativeSkillsRemoveUser(e.name);
                } catch (Throwable ignored) { }
                pulse("discover_skill_removed");
                if (refresh != null) refresh.run();
            })
            .show();
    }

    /** A marketplace row's detail: the listing's own
     *  words and its Install or Remove button, the
     *  store screen's dialog in this surface's shape. */
    public static void openListingDetail(final Activity act,
                                         final DiscoverCatalog.Entry e,
                                         final Runnable refresh) {
        StringBuilder body = new StringBuilder();
        if (e.description != null && !e.description.isEmpty()) {
            body.append(e.description);
        }
        if (e.source != null && !e.source.isEmpty()) {
            if (body.length() > 0) body.append("\n\n");
            body.append("From ").append(e.source).append(".");
        }
        AlertDialog.Builder b = new AlertDialog.Builder(act)
            .setTitle(e.name)
            .setMessage(body.toString())
            .setNegativeButton("Close", null);
        if (e.state == DiscoverCatalog.STATE_INSTALLED) {
            b.setPositiveButton("Remove", (d, w) ->
                DiscoverSkillStore.remove(act, e, refresh));
        } else {
            b.setPositiveButton("Install", (d, w) ->
                DiscoverSkillStore.install(act, e, refresh));
        }
        b.show();
    }

    // ---- The Skills tab's create door ----

    /** Create manually: the Skills screen opened
     *  straight into its editor. */
    public static void createSkillManually(Activity act) {
        Intent i = new Intent(act, SkillsActivity.class);
        i.putExtra(SkillsActivity.EXTRA_CREATE_MANUAL, true);
        act.startActivity(i);
    }

    /** Create with the assistant: ask for the goal in
     *  plain words, then open a new chat carrying the
     *  create request as its first run. The
     *  agent-authored road (the skill tools) writes
     *  the skill and it lands live in the library. */
    public static void createSkillWithAssistant(final Activity act) {
        final EditText goal = new EditText(act);
        goal.setHint(DiscoverConfig.CREATE_GOAL_HINT);
        new AlertDialog.Builder(act)
            .setTitle(DiscoverConfig.CREATE_GOAL_TITLE)
            .setView(goal)
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Create", (d, w) -> {
                String text = goal.getText() == null
                    ? "" : goal.getText().toString().trim();
                if (text.isEmpty()) {
                    Toast.makeText(act,
                        "Describe the goal first.",
                        Toast.LENGTH_SHORT).show();
                    return;
                }
                ChatStore.ThreadData t = ChatStore.create("");
                try {
                    Pals.applyActive(act, t);
                } catch (Throwable ignored) { }
                ChatStore.save(act, t);
                UiSettings.setLastOpenedThread(act, t.id);
                Intent i = new Intent(act, MainActivity.class);
                i.putExtra(MainActivity.EXTRA_THREAD_ID, t.id);
                i.putExtra(MainActivity.EXTRA_RUN_TEXT,
                    String.format(DiscoverConfig.CREATE_SKILL_RUN_TEXT,
                        text));
                pulse("discover_skill_create_assistant");
                act.startActivity(i);
            })
            .show();
    }
}
