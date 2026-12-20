#!/usr/bin/env python3
"""Generates module-map diagrams for the eight studied repos.

Same visual language as ../diagrams.py (the harness plan figures):
dark ink on light fills, Liberation Sans labels, muted layer colors.
Every tile below names a real directory or file read from the repo's
actual tree in this work cycle (local clones under
~/workspace/phone-agent-rust/source/, GitHub trees read 2026-12-15).
Run: python3 repo_diagrams.py [outdir]
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
from diagrams import SVG, PAL, INK, MUTED, BORDER, FAINT  # noqa: E402

SUB = "#45586a"


def wrap(text, maxchars):
    words, lines, cur = text.split(), [], ""
    for wd in words:
        if len(cur) + len(wd) + 1 <= maxchars:
            cur = (cur + " " + wd).strip()
        else:
            if cur:
                lines.append(cur)
            cur = wd
    if cur:
        lines.append(cur)
    return lines or [""]


def fit_size(text, base, tile_w, bold=True):
    """Shrink font until the single-line text fits the tile."""
    factor = 0.60 if bold else 0.52
    size = base
    while size > 10.5 and len(text) * factor * size > tile_w - 14:
        size -= 0.5
    return size


def layered(title, subtitle, layers):
    """layers: [(label, pal_key, [(name, sub), ...]), ...]"""
    TX, TW = 138, 814
    TH, RGAP, LGAP = 58, 8, 12
    # plan rows
    sub_lines = wrap(subtitle, 100)[:2]
    y_start = 74 + (len(sub_lines) - 1) * 19
    plan = []
    total_h = y_start
    for label, key, tiles in layers:
        n = len(tiles)
        cols = n if n <= 4 else 3
        rows = (n + cols - 1) // cols
        lh = rows * TH + (rows - 1) * RGAP
        plan.append((label, key, tiles, cols, rows, lh))
        total_h += lh + LGAP
    total_h += 6
    s = SVG(960, total_h)
    s.text(480, 30, title, 22, bold=True)
    for ln_i, ln in enumerate(sub_lines):
        s.text(480, 55 + ln_i * 19, ln, 15, fill=MUTED)
    y = y_start
    for label, key, tiles, cols, rows, lh in plan:
        fill, border = PAL[key]
        s.rect(6, y, 120, lh, "#f7f9fb", FAINT, 1.0, 6)
        lab_lines = wrap(label, 11)
        for li, lt in enumerate(lab_lines[:2]):
            s.text(66, y + lh / 2 + 5.5 + (li - (len(lab_lines[:2]) - 1) / 2) * 16,
                   lt, 13.5, bold=True, fill="#37485a", spacing="0.5")
        for idx, (name, sub) in enumerate(tiles):
            r, c = divmod(idx, cols)
            in_row = min(cols, len(tiles) - r * cols)
            tw = (TW - 8 * (in_row - 1)) / in_row
            x = TX + c * (tw + 8)
            yy = y + r * (TH + RGAP)
            s.rect(x, yy, tw, TH, fill, border, 1.5)
            ns = fit_size(name, 15.5, tw, True)
            s.text(x + tw / 2, yy + 21, name, ns, bold=True)
            maxc = max(10, int((tw - 14) / 6.3))
            for li, sl in enumerate(wrap(sub, maxc)[:2]):
                s.text(x + tw / 2, yy + 38 + li * 14.5, sl, 12.5, fill=SUB)
        y += lh + LGAP
    return s


# ------------------------------------------------------------------ repos
def anythingllm():
    return layered(
        "ANYTHINGLLM MOBILE: THE MODULE MAP",
        "React Native app. Screens and components up top; the machinery lives in folders under src/utils.",
        [
            ("FACE", "face", [
                ("screens/", "Home, WorkspaceChat, Onboarding, +5 more"),
                ("components/", "24 folders, one per piece"),
                ("assistant/", "AssistantApp, the app shell"),
                ("contexts/ + hooks/", "about 30 use* hooks"),
            ]),
            ("BRAIN", "brain", [
                ("utils/chat", "chat turn handling"),
                ("utils/ToolsManager", "the tool registry"),
                ("utils/Memories", "the memory store"),
                ("quickContext/", "context helpers"),
            ]),
            ("PROVIDERS", "prov", [
                ("utils/AiProviders", "the provider catalog"),
                ("utils/anthropic", "the Anthropic door"),
                ("utils/chatgpt · openai", "the ChatGPT and OpenAI doors"),
                ("utils/Embedder", "embeddings"),
            ]),
            ("DATA", "supply", [
                ("database/", "schema, migrations, models"),
                ("store/", "ModelStore, UIStore"),
                ("services/downloads", "model downloads"),
                ("utils/VectorDB.ts", "the vector store"),
            ]),
            ("PLATFORM", "engine", [
                ("App.tsx + index.js", "the React Native entry"),
                ("android/ · ios/", "the native shells"),
                ("utils/DocumentParser", "PDF and doc parsing"),
                ("utils/ScheduledJobs", "background jobs"),
            ]),
        ])


def pocketpal():
    return layered(
        "POCKETPAL AI: THE MODULE MAP",
        "React Native app, the fullest local-model app of the set: 886 TypeScript files in src, tests left out. A store, a service, a folder for every job.",
        [
            ("FACE", "face", [
                ("screens/", "chat, models, pals, settings"),
                ("components/", "one folder per piece"),
                ("theme/ + locales/", "look and language"),
            ]),
            ("BRAIN", "brain", [
                ("services/agent", "pal agent runs"),
                ("api/completionEngines", "the engine switchboard"),
                ("hooks/", "screen logic hooks"),
            ]),
            ("ENGINES", "engine", [
                ("api/llamaServer", "llama.cpp server client"),
                ("api/servers + openai.ts", "remote server doors"),
                ("api/hf.ts", "Hugging Face catalog"),
                ("services/localApiServer", "the phone as a server"),
            ]),
            ("STATE", "supply", [
                ("store/", "16 MobX stores, one per domain"),
                ("repositories/", "the data access layer"),
                ("database/", "the local database"),
                ("services/downloads", "model downloads"),
            ]),
            ("EXTRAS", "conn", [
                ("services/asr · tts · voice", "speech in and out"),
                ("services/memory", "pal memory"),
                ("services/palshub + talents", "the pal catalog"),
                ("__automation__/", "test automation bridge"),
            ]),
        ])


def closepaw():
    return layered(
        "CLOSEPAW: THE MODULE MAP",
        "Native Kotlin app, one Gradle module, package per job under ai.closepaw. 376 Kotlin files in the app source, none over about 970 lines.",
        [
            ("FACE", "face", [
                ("ui/chat · capsule · overlay", "chat and floating capsule"),
                ("ui/settings · viewer", "settings and trace viewer"),
                ("ui/onboarding · navigation", "first run and routing"),
                ("app/MainActivity.kt", "951 lines, the front door"),
            ]),
            ("BRAIN", "brain", [
                ("agent/AgentTurnRunner", "one turn, start to finish"),
                ("agent/TurnPlanningPhaseRunner", "plans the turn"),
                ("agent/TurnExecutionPhaseRunner", "runs the plan"),
                ("agent/cognition · definition", "thinking and agent defs"),
            ]),
            ("HANDS", "hands", [
                ("perception/", "reads the screen"),
                ("tool/", "the tool set"),
                ("browser/", "CDP browser over AIDL"),
                ("termux/ + platform/", "shell and device doors"),
            ]),
            ("PROVIDERS", "prov", [
                ("llm/LLMClientFactory", "builds the right client"),
                ("llm/LFMLLMClient", "on-device LFM models"),
                ("llm/Codex* · OpenAI*", "the cloud clients"),
                ("llm/ModelCatalog", "catalog and discovery"),
            ]),
            ("MEMORY", "supply", [
                ("session/AgentSession.kt", "731 lines, the run record"),
                ("memory/ · history/", "recall and past runs"),
                ("assets/app_skills/", "one folder per target app"),
                ("trace/ · debug/", "every step recorded"),
            ]),
            ("SIDECARS", "found", [
                ("eval/", "Python scoring harness"),
                ("inspection_tool/", "Python replay tools"),
                ("doc/", "dev, main, release notes"),
            ]),
        ])


def androidharness_map():
    return layered(
        "ANDROIDHARNESS: THE MODULE MAP",
        "Native Kotlin app, package per job, but a few very large files carry the center. 764 Kotlin files and 169,212 lines in the app source.",
        [
            ("FACE", "face", [
                ("ui/chat", "ChatScreen.kt, 3,677 lines"),
                ("ui/settings", "SettingsScreen.kt, 3,115 lines"),
                ("ui/projects · files · stats", "the side rooms"),
                ("MainActivity + HarnessApp", "the entry points"),
            ]),
            ("BRAIN", "brain", [
                ("agent/AgentEngine.kt", "2,915 lines, assembles all"),
                ("agent/RunManager.kt", "1,973 lines, run control"),
                ("core/ChatExperience.kt", "the Chat side prompt"),
                ("core/response/RichResponse", "the UI catalog block"),
            ]),
            ("TOOLS", "hands", [
                ("tools/Tool.kt", "ToolRegistry.default()"),
                ("tools/File · Git · GitHub", "workspace tools"),
                ("tools/Browser · AppSettings", "device tools"),
                ("tools/mcp/ + plugins/", "outside tools"),
            ]),
            ("PROVIDERS", "prov", [
                ("llm/AnthropicProvider", "the Anthropic door"),
                ("llm/OpenAiCompatProvider", "OpenAI-style doors"),
                ("llm/HarnessProvider", "the free shelf"),
                ("llm/FallbackProvider", "the chain of backups"),
            ]),
            ("WORLD", "supply", [
                ("data/env/LinuxEnvironment", "2,076 lines, Linux on phone"),
                ("browser/BrowserController", "1,974 lines"),
                ("workspace/ · repomap/", "project and repo map"),
                ("skills/ + assets/skills/", "24 bundled playbooks"),
            ]),
        ])


def androidharness_flow():
    s = SVG(960, 448)
    s.text(480, 30, "ANDROIDHARNESS: ONE REQUEST, ASSEMBLED FRESH", 21, bold=True)
    s.text(480, 55, "AgentEngine.roundRequest() builds the whole context on every request. Nothing is a fixed prompt.",
           15, fill=MUTED)
    boxes = [
        ("CORE PROMPT", "Code: systemPrompt()", "Chat: ChatExperience SYSTEM_PROMPT", "brain"),
        ("RICH-RESPONSE CATALOG", "core/response/RichResponse", "the INSTRUCTIONS block", "brain"),
        ("SKILLS (Code only)", "skills catalog + the bundled", "operating-guide skill, pre-loaded", "brain"),
        ("ENVIRONMENT BLOCK", "runtimeEnvironment()", "refreshed before every request", "prov"),
        ("SECTION EXTRA", "Code: the todo list", "Chat: the image inventory", "prov"),
        ("TOOL SCHEMAS", "ToolRegistry: 52 base tools in Code, 26 in Chat,", "filtered per chat", "hands"),
    ]
    bw, bh, gx, gy = 302, 66, 14, 16
    x0, y0 = 14, 72
    centers = []
    for i, (name, l1, l2, key) in enumerate(boxes):
        r, c = divmod(i, 3)
        x = x0 + c * (bw + gx)
        y = y0 + r * (bh + gy)
        fill, border = PAL[key]
        s.rect(x, y, bw, bh, fill, border, 1.5)
        s.text(x + bw / 2, y + 22, name, 14.5, bold=True, spacing="0.5")
        s.text(x + bw / 2, y + 41, l1, 13, fill=SUB)
        s.text(x + bw / 2, y + 57, l2, 13, fill=SUB)
        centers.append((x + bw / 2, y + bh))
    bar_y = y0 + 2 * bh + gy + 26
    for i, (cx, cy) in enumerate(centers):
        if i < 3:  # top row feeds the row below it
            s.arrow(cx, cy, cx, y0 + bh + gy, sw=1.5)
        else:  # bottom row feeds the assembly bar
            s.arrow(cx, cy, cx, bar_y, sw=1.5)
    s.rect(14, bar_y, 932, 54, "#e9eef7", PAL["brain"][1], 1.8)
    s.text(480, bar_y + 23, "AgentEngine.roundRequest() PUTS IT TOGETHER", 16, bold=True, spacing="0.5")
    s.text(480, bar_y + 44, "system prompt + environment + section extra, with the tool schemas riding alongside",
           13.5, fill=SUB)
    out_y = bar_y + 54 + 24
    s.arrow(480, bar_y + 54, 480, out_y, sw=1.6)
    s.rect(190, out_y, 580, 54, "#e6f4f6", PAL["prov"][1], 1.8)
    s.text(480, out_y + 23, "llm/ PROVIDER SENDS IT", 16, bold=True, spacing="0.5")
    s.text(480, out_y + 44, "FallbackProvider walks the backup chain when a call fails",
           13.5, fill=SUB)
    s.text(480, out_y + 54 + 34,
           "Standing load before the first user word: about 14.3K tokens in Chat, 21.9K to 23.7K in Code.",
           15, bold=True, fill="#37485a")
    return s


def operit():
    return layered(
        "OPERIT: THE MODULE MAP",
        "Android monorepo: Gradle modules for the engines, one big :app in packages. Package root com.ai.assistance.operit.",
        [
            ("MODULES", "found", [
                (":app", "the whole product"),
                (":llama · :mnn", "llm/ engine modules"),
                (":terminal · :quickjs", "shell and JS engines"),
                (":showerclient", "the desktop link client"),
            ]),
            ("FACE", "face", [
                ("ui/", "the Compose screens"),
                ("widget/", "home-screen widgets"),
                ("api/voice/", "TTS, one file per provider"),
                ("api/speech/", "STT: Sherpa, Deepgram, +2"),
            ]),
            ("BRAIN", "brain", [
                ("core/tools/", "AIToolHandler + registration"),
                ("core/tools/mcp · skill · js", "tool families as subpackages"),
                ("core/chat/", "AIMessageManager + plugins"),
                ("core/workflow/", "WorkflowExecutor + schedulers"),
            ]),
            ("PROVIDERS", "prov", [
                ("api/chat/EnhancedAIService", "the chat engine"),
                ("api/chat/llmprovider/", "the provider doors"),
                ("provider/", "the provider package"),
                ("core/config/", "SystemPromptConfig + prompts"),
            ]),
            ("WORLD", "hands", [
                ("integrations/ · plugins/", "outside connections"),
                ("services/", "background services"),
                ("data/", "stores and models"),
                ("assets/", "bundled helper APKs"),
            ]),
            ("EXTRAS", "supply", [
                ("avator/ modules", "dragonbones, mmd, fbx"),
                ("web-chat/", "a separate web UI"),
                ("app/src/main/cpp", "native stream code"),
                ("examples/ · docs/", "samples and docs"),
            ]),
        ])


def openghost():
    return layered(
        "OPENGHOST: THE MODULE MAP",
        "Electron desktop app with no src folder at all: 148 plain JavaScript files flat at the repo root.",
        [
            ("ENTRY", "found", [
                ("index.html", "334 lines, the shell"),
                ("script.js", "627 lines, the wiring"),
                ("styles.css + blocks*.css", "the look"),
            ]),
            ("AGENT", "brain", [
                ("agent-plan.js", "plans with proof checks"),
                ("agent-tools.js", "the tool set"),
                ("agent-prompt.js", "the prompt"),
                ("approval-card.js · ask-card.js", "the permission cards"),
            ]),
            ("FEATURES", "face", [
                ("calendar*.js", "7 files, one family prefix"),
                ("settings-*.js", "10 files, one per page"),
                ("diagram*.js", "the drawing engine"),
                ("routines*.js · skills.js", "routines and skills"),
            ]),
            ("MORE", "supply", [
                ("browser-panel.js", "its own browser panel"),
                ("memory.js · chat-store.js", "memory and chats"),
                ("providers.js", "the provider doors"),
                ("i18n*.js", "base file plus 6 languages"),
            ]),
            ("DESKTOP", "engine", [
                ("desktop/main.js", "the Electron main process"),
                ("desktop/llm.js", "the model calls"),
                ("desktop/browser.js", "the browser engine side"),
                ("desktop/keys.js + 28 more", "key holding and the rest of the folder"),
            ]),
        ])


def paddler():
    return layered(
        "PADDLER: THE MODULE MAP",
        "Rust workspace: 57 crates laid flat at the root, one crate per job, families by name prefix.",
        [
            ("AGENT SIDE", "brain", [
                ("paddler_agent", "the node agent"),
                ("paddler_agent_runtime", "runs the llama.cpp slots"),
                ("paddler_agent_decision", "slot decisions"),
                ("paddler_agent_text_generation", "the generation path"),
                ("paddler_agent_embeddings", "embeddings"),
                ("paddler_agent_status", "health reporting"),
            ]),
            ("BALANCER", "prov", [
                ("paddler_balancer", "the load balancer"),
                ("paddler_balancer_openai_service", "the OpenAI-style door"),
                ("paddler_balancer_typesafe_service", "the typed door"),
                ("paddler_balancer_state_database", "the state store"),
                ("paddler_balancer_dashboard_assets", "admin panel assets"),
            ]),
            ("EDGE", "face", [
                ("paddler_cli", "the command line"),
                ("paddler_client", "the Rust client"),
                ("paddler_client_javascript", "the JS client"),
                ("paddler_bootstrap", "startup"),
            ]),
            ("SHARED", "supply", [
                ("paddler_messaging · outbox", "message plumbing"),
                ("paddler_openai_translation", "API translation"),
                ("paddler_download_manager", "model downloads"),
                ("paddler_model_source", "where models come from"),
            ]),
            ("TESTS", "found", [
                ("*_tests crates", "sibling test crates, 14 of them"),
                ("*_fixture crates", "shared test fixtures"),
                ("paddler_cluster_harness", "whole-cluster tests"),
            ]),
        ])


def rustingstrata():
    return layered(
        "RUSTINGSTRATA: THE MODULE MAP",
        "A single Rust crate: folders for backends and model families, but the load-bearing files are very large. 81 Rust files and 79,138 lines in src.",
        [
            ("ENTRY", "found", [
                ("src/main.rs", "9,050 lines: CLI and more"),
                ("src/serve.rs", "1,775 lines: the server"),
                ("src/lib.rs", "the library root"),
            ]),
            ("ENGINE", "engine", [
                ("src/gpu_model.rs", "6,301 lines: GPU forward"),
                ("src/model.rs", "2,480 lines: CPU forward"),
                ("src/gguf.rs", "1,625 lines: file reading"),
                ("src/weights · ops · sampling", "the math pieces"),
                ("src/kv_turbo · expert_cache", "cache and MoE experts"),
                ("src/cpu_moe · cpu_worker", "experts on the CPU"),
            ]),
            ("BACKENDS", "prov", [
                ("src/cuda/", "the NVIDIA backend"),
                ("src/vulkan/", "the Vulkan backend"),
                ("src/hip/", "the AMD backend"),
            ]),
            ("MODEL FAMILIES", "brain", [
                ("src/deepseek/ · glm/", "family code"),
                ("src/gemma4/ · hy4/", "family code"),
                ("src/gigachat4/ · inkling2/", "family code"),
                ("src/kolibri/ · raon/", "family code"),
            ]),
            ("EXTRAS", "supply", [
                ("src/quant/ · vision/ · web/", "quant, images, chat page"),
                ("src/tokenizer · grammar", "text in, shape out"),
                ("src/hf · update · mcp", "downloads, self-update, MCP"),
                ("docs/ · examples/ · tools/", "one doc per topic"),
            ]),
        ])


BUILDERS = [
    ("anythingllm-mobile.svg", anythingllm),
    ("pocketpal-ai.svg", pocketpal),
    ("closepaw.svg", closepaw),
    ("androidharness-map.svg", androidharness_map),
    ("androidharness-flow.svg", androidharness_flow),
    ("operit.svg", operit),
    ("openghost.svg", openghost),
    ("paddler.svg", paddler),
    ("rustingstrata.svg", rustingstrata),
]

if __name__ == "__main__":
    outdir = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
    os.makedirs(outdir, exist_ok=True)
    for name, fn in BUILDERS:
        svg = fn()
        svg.render(os.path.join(outdir, name))
        print("wrote", name, svg.w, "x", svg.h)
