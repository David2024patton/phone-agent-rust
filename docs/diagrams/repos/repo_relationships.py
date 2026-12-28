#!/usr/bin/env python3
"""Generates relationship diagrams for the eight studied repos.

Companion to repo_diagrams.py (the module maps). Same visual language
as ../diagrams.py: dark ink on light fills, Liberation Sans labels,
muted layer colors. Here the arrows carry the meaning: every edge was
traced to a real import, require, dependency line, or call site in the
repo's actual tree in this work cycle (local clones under
~/workspace/phone-agent-rust/source/, fresh shallow clones under
~/workspace/repo-relationship-clones/). Arrows point from caller or
dependent to callee or dependency, or along data flow where that is
the truer relation. Only the load-bearing edges are drawn.
Run: python3 repo_relationships.py [outdir]
"""
import os
import sys

sys.path.insert(0, os.path.dirname(os.path.dirname(os.path.abspath(__file__))))
sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from diagrams import SVG, PAL, INK, MUTED, BORDER, FAINT  # noqa: E402
from repo_diagrams import wrap, fit_size  # noqa: E402

SUB = "#45586a"
EDGE = "#5b7186"


def header(s, title, subtitle):
    s.text(480, 30, title, 22, bold=True)
    lines = wrap(subtitle, 100)[:2]
    for i, ln in enumerate(lines):
        s.text(480, 55 + i * 19, ln, 15, fill=MUTED)
    return 74 + (len(lines) - 1) * 19


def node(s, x, y, w, h, title, sub, key):
    fill, border = PAL[key]
    s.rect(x, y, w, h, fill, border, 1.5)
    ns = 15.5
    est = len(title) * 0.64 * ns
    if est > w - 16:
        ns = ns * (w - 16) / est
    lines = wrap(sub, max(10, int((w - 14) / 6.3)))[:2]
    if len(lines) == 1:
        s.text(x + w / 2, y + 24, title, ns, bold=True)
        s.text(x + w / 2, y + 45, lines[0], 12.5, fill=SUB)
    else:
        s.text(x + w / 2, y + 21, title, ns, bold=True)
        for li, ln in enumerate(lines):
            s.text(x + w / 2, y + 38 + li * 14.5, ln, 12.5, fill=SUB)


def path_arrow(s, pts, sw=1.7, dash=None, color=EDGE):
    for i in range(len(pts) - 2):
        s.line(pts[i][0], pts[i][1], pts[i + 1][0], pts[i + 1][1],
               stroke=color, sw=sw, dash=dash)
    s.arrow(pts[-2][0], pts[-2][1], pts[-1][0], pts[-1][1], stroke=color, sw=sw)


def elabel(s, x, y, text, size=12):
    w = len(text) * size * 0.52 + 10
    s.rect(x - w / 2, y - size * 0.78, w, size * 1.4, "#ffffff", "none", 0, 2,
           opacity=0.92)
    s.text(x, y + size * 0.34, text, size, fill="#37485a")


# ------------------------------------------------------------------ 1
def anythingllm_rel():
    s = SVG(960, 690)
    y0 = header(s, "ANYTHINGLLM MOBILE: WHO CALLS WHOM",
                "Two choke points: the provider base class for chat, UIStore for state. "
                "Arrows point from caller to callee.")
    R = [100, 192, 284, 376, 468, 560]
    C = [14, 336, 658]
    W, H = 288, 64
    node(s, C[0], R[0], W, H, "screens/ + components/", "WorkspaceChat, TopBar, drawers", "face")
    node(s, C[1], R[0], W, H, "store/UIStore", "MobX singleton, about 70 direct importers", "supply")
    node(s, C[2], R[0], W, H, "LLMPreferenceContext", "contexts/: reads the preference, builds the provider", "brain")
    node(s, C[0], R[1], W, H, "hooks/useChatHandler", "drives every chat turn", "brain")
    node(s, C[1], R[1], W, H, "utils/AiProviders: getLLM", "a static switch, 21 provider folders", "prov")
    node(s, C[2], R[1], W, H, "provider folders", "anthropic, openai, chatgpt, ollama, +17", "prov")
    node(s, C[0], R[2], W, H, "transports", "anthropic/ openai/ openaiResponses/ lite clients", "engine")
    node(s, C[1], R[2], W, H, "baseOpenAILikeProvider", "the chat choke point: chat() + buildPrompt()", "prov")
    node(s, C[2], R[2], W, H, "onDevice/ provider", "the 'native' case of the switch", "prov")
    node(s, C[0], R[3], W, H, "utils/ToolsManager", "the tool loop runs inside every chat", "hands")
    node(s, C[1], R[3], W, H, "utils/Memories", "MemoryManager.forPrompt()", "supply")
    node(s, C[2], R[3], W, H, "utils/VectorDB", "semantic search, native ObjectBox module", "supply")
    node(s, C[0], R[4], W, H, "database/ (WatermelonDB)", "workspaces, chats, documents, memories", "supply")
    node(s, C[1], R[4], W, H, "utils/Embedder", "on-device only, even for cloud chat", "engine")
    node(s, C[2], R[4], W, H, "llama.rn (native)", "the on-device GGUF runtime", "engine")
    node(s, C[0], R[5], W, H, "hooks/useModelManager", "the live download path: atomicDownload, RNFS", "supply")
    node(s, C[1], R[5], W, H, "utils/api/hf + hfGguf", "the Hugging Face catalog doors", "prov")
    node(s, C[2], R[5], W, H, "imported models registry", "AsyncStorage via UIStore, not the database", "supply")
    # edges
    path_arrow(s, [(302, 132), (336, 132)])
    elabel(s, 319, 124, "imports uiStore")
    path_arrow(s, [(158, 164), (158, 192)])
    elabel(s, 226, 178, "WorkspaceChat imports the hook")
    path_arrow(s, [(658, 132), (624, 132)])
    elabel(s, 641, 124, "reads uiStore")
    path_arrow(s, [(794, 164), (794, 178), (480, 178), (480, 192)])
    elabel(s, 637, 172, "getLLM(provider, config)")
    path_arrow(s, [(624, 224), (658, 224)])
    elabel(s, 641, 216, "the switch")
    path_arrow(s, [(624, 238), (641, 238), (641, 300), (658, 300)])
    elabel(s, 641, 262, "case 'native'")
    path_arrow(s, [(794, 256), (794, 270), (520, 270), (520, 284)])
    elabel(s, 657, 264, "extend the base class")
    path_arrow(s, [(336, 316), (302, 316)])
    elabel(s, 319, 308, "lite clients")
    path_arrow(s, [(400, 348), (400, 362), (158, 362), (158, 376)])
    elabel(s, 279, 356, "toolCallLoop inside chat()")
    path_arrow(s, [(480, 348), (480, 376)])
    elabel(s, 522, 362, "forPrompt()")
    path_arrow(s, [(624, 316), (641, 316), (641, 408), (658, 408)])
    elabel(s, 641, 366, "runSemanticSearch")
    path_arrow(s, [(380, 440), (380, 454), (240, 454), (240, 468)])
    elabel(s, 310, 448, "Memory model rows")
    path_arrow(s, [(480, 440), (480, 468)])
    elabel(s, 524, 454, "getEmbedder('native')")
    path_arrow(s, [(624, 500), (658, 500)])
    elabel(s, 641, 492, "initLlama")
    path_arrow(s, [(860, 348), (860, 362), (953, 362), (953, 500), (946, 500)])
    elabel(s, 906, 356, "llamaRn wrapper")
    path_arrow(s, [(240, 624), (240, 638), (480, 638), (480, 624)])
    elabel(s, 360, 632, "downloadFileAtomic")
    path_arrow(s, [(624, 592), (658, 592)])
    s.text(480, 676, "Dead code warning: store/ModelStore has zero importers in src/; the live model path runs through hooks.",
           14, fill="#37485a")
    return s


# ------------------------------------------------------------------ 2
def pocketpal_rel():
    s = SVG(960, 700)
    header(s, "POCKETPAL AI: WHO CALLS WHOM",
           "A hub with a lock on it: ModelStore builds the one engine, and every generation "
           "takes the single lease on it.")
    R = [100, 192, 284, 376, 468, 560]
    C = [14, 336, 658]
    W, H = 288, 64
    node(s, C[0], R[0], W, H, "screens/ + components/", "ChatScreen, ModelsScreen, ChatView", "face")
    node(s, C[1], R[0], W, H, "hooks/useChatSession", "drives the chat turn", "brain")
    node(s, C[2], R[0], W, H, "store/ singletons (16)", "ChatSessionStore, PalStore, ServerStore...", "supply")
    node(s, C[0], R[1], W, H, "services/agent: runAgent", "store-free; the engine is injected", "brain")
    node(s, C[1], R[1], W, H, "store/ModelStore", "THE HUB: owns the one engine slot", "supply")
    node(s, C[2], R[1], W, H, "store/HFStore + api/hf", "the Hugging Face catalog door", "prov")
    node(s, C[0], R[2], W, H, "api/completionEngines", "two classes, one CompletionEngine interface", "prov")
    node(s, C[1], R[2], W, H, "store/generationLease", "one generation at a time, first come first served", "found")
    node(s, C[2], R[2], W, H, "repositories/", "ChatSessionRepository, PalRepository", "supply")
    node(s, C[0], R[3], W, H, "llama.rn (native)", "LocalCompletionEngine, fully in-process", "engine")
    node(s, C[1], R[3], W, H, "api/openai", "the OpenAI-style client", "prov")
    node(s, C[2], R[3], W, H, "services/downloads", "DownloadManager over RNFS", "supply")
    node(s, C[0], R[4], W, H, "remote servers (user's)", "OpenAI-style doors + llama.cpp router servers", "engine")
    node(s, C[1], R[4], W, H, "services/localApiServer", "the phone as a server, TCP 127.0.0.1:8080", "prov")
    node(s, C[2], R[4], W, H, "on-device files (RNFS)", "models/ folder: the GGUF files themselves", "engine")
    node(s, C[0], R[5], W, H, "database/ (WatermelonDB)", "SQLite: sessions, messages, pals", "supply")
    node(s, C[1], R[5], W, H, "services/memory", "a RAM fit checker, not a memory store", "found")
    node(s, C[2], R[5], W, H, "api/llamaServer (client)", "client for a REMOTE llama.cpp server", "prov")
    # edges
    path_arrow(s, [(302, 132), (336, 132)])
    elabel(s, 319, 124, "the hook")
    path_arrow(s, [(158, 100), (158, 94), (794, 94), (794, 100)])
    elabel(s, 400, 88, "screens import the stores directly")
    path_arrow(s, [(641, 94), (641, 206), (624, 206)])
    elabel(s, 641, 118, "modelStore too")
    path_arrow(s, [(480, 164), (480, 192)])
    elabel(s, 556, 178, "acquireGeneration()")
    path_arrow(s, [(400, 164), (400, 178), (158, 178), (158, 192)])
    elabel(s, 279, 172, "runAgent(engine, talents)")
    path_arrow(s, [(158, 256), (158, 284)])
    elabel(s, 150, 272, "engine.completion()")
    path_arrow(s, [(400, 256), (400, 270), (200, 270), (200, 284)])
    elabel(s, 315, 262, "constructs both engine classes")
    path_arrow(s, [(520, 256), (520, 284)])
    elabel(s, 480, 270, "lease wraps the engine")
    path_arrow(s, [(158, 348), (158, 376)])
    elabel(s, 240, 362, "LlamaContext.completion")
    path_arrow(s, [(336, 230), (319, 230), (319, 408), (302, 408)])
    elabel(s, 290, 402, "initLlama")
    path_arrow(s, [(302, 316), (336, 316)])
    elabel(s, 319, 308, "OpenAI engine")
    path_arrow(s, [(480, 440), (480, 454), (158, 454), (158, 468)])
    elabel(s, 319, 448, "POST /v1/chat/completions")
    path_arrow(s, [(624, 224), (658, 224)])
    elabel(s, 641, 216, "fetchModelFiles")
    path_arrow(s, [(624, 246), (633, 246), (633, 408), (658, 408)])
    elabel(s, 633, 420, "startDownload")
    path_arrow(s, [(794, 440), (794, 468)])
    elabel(s, 860, 454, "writes the GGUF file")
    path_arrow(s, [(658, 132), (649, 132), (649, 316), (658, 316)])
    elabel(s, 649, 300, "repositories")
    path_arrow(s, [(794, 348), (794, 362), (311, 362), (311, 592), (302, 592)])
    elabel(s, 550, 356, "WatermelonDB collections")
    path_arrow(s, [(360, 468), (360, 454), (319, 454), (319, 316), (336, 316)])
    elabel(s, 319, 382, "lease.engine, local only")
    path_arrow(s, [(624, 240), (653, 240), (653, 576), (658, 576)])
    elabel(s, 653, 264, "ServerStore + RouterStore call it")
    path_arrow(s, [(624, 214), (645, 214), (645, 592), (658, 592)])
    elabel(s, 645, 552, "checkNow: will it fit?")
    s.text(480, 686, "Not drawn: services/memory imports modelStore back, a real cycle; and api/llamaServer never starts a server, it only calls one.",
           14, fill="#37485a")
    return s


# ------------------------------------------------------------------ 3
def closepaw_rel():
    s = SVG(960, 886)
    header(s, "CLOSEPAW: WHO CALLS WHOM",
           "A chain with a wiring closet: one narrow path down the middle, a clean split "
           "at the turn, everything built in SessionServices.")
    W, H = 288, 60
    CX = 336
    node(s, CX, 92, W, H, "app/MainActivity + ui/chat", "sends text; never touches the runner", "face")
    node(s, CX, 176, W, H, "session/SessionCoordinator", "submit(text), createAndSubmit", "brain")
    node(s, CX, 260, W, H, "session/AgentSession", "owns the run and its record", "brain")
    node(s, CX, 344, W, H, "agent/Agent + SessionAgentRunner", "the turn loop", "brain")
    node(s, CX, 428, W, H, "agent/AgentTurnRunner", "one turn: capture, plan, execute", "brain")
    node(s, 658, 176, W, H, "session/SessionServices", "THE WIRING HUB: builds all of it", "found")
    node(s, 658, 344, W, H, "history/SessionRecordingService", "checkpoints to SessionStorage files", "supply")
    node(s, 14, 512, W, H, "agent/TurnPlanningPhaseRunner", "thinks, never touches a tool", "brain")
    node(s, CX, 512, W, H, "platform + perception/Perceptor", "captureScreen() in, prompt JSON out", "engine")
    node(s, 658, 512, W, H, "agent/TurnExecutionPhaseRunner", "acts, never touches a model", "hands")
    node(s, 14, 596, W, H, "agent/AgentModelResolver", "picks the client for this turn", "prov")
    node(s, CX, 596, W, H, "agent/Turn -> llm/LLMClient", "chatWithToolsStreaming", "prov")
    node(s, 658, 596, W, H, "tool/ToolRouter", "registry lookup, then the policy check", "hands")
    node(s, 14, 680, W, H, "llm/LLMClientFactory", "builds the CLOUD clients only", "prov")
    node(s, CX, 680, W, H, "llm clients", "OpenAI, Codex, ChatCompletion, + LFM direct", "prov")
    node(s, 658, 680, W, H, "tool/impl tools", "MobileAction, Shell, BrowserScript, Termux...", "hands")
    node(s, 14, 764, W, H, "cognition: prompt, skills, recall", "app skills per package, MemoryRecaller", "brain")
    node(s, CX, 764, W, H, "history/HistoryManager", "records every call and output", "supply")
    node(s, 658, 764, W, H, "browser chain", "BrowserSessionManager, CDP, Shizuku, Chrome", "engine")
    # chain down the middle
    path_arrow(s, [(480, 152), (480, 176)])
    elabel(s, 548, 164, "submit")
    path_arrow(s, [(480, 236), (480, 260)])
    elabel(s, 560, 248, "session.submit(Op.UserInput)")
    path_arrow(s, [(480, 320), (480, 344)])
    elabel(s, 405, 332, "agentRunner.start")
    path_arrow(s, [(480, 404), (480, 428)])
    elabel(s, 544, 416, "executeTurn loop")
    # wiring hub
    path_arrow(s, [(794, 236), (794, 290), (624, 290)], dash="6 4")
    elabel(s, 709, 284, "wires everything")
    path_arrow(s, [(560, 320), (560, 332), (794, 332), (794, 344)])
    elabel(s, 700, 324, "checkpoints on every change")
    # the split
    path_arrow(s, [(400, 488), (400, 500), (200, 500), (200, 512)])
    elabel(s, 300, 494, "snapshot + goal")
    path_arrow(s, [(480, 488), (480, 512)])
    elabel(s, 540, 500, "captureScreen() first")
    path_arrow(s, [(560, 488), (560, 500), (760, 500), (760, 512)])
    elabel(s, 660, 494, "arbitration.selectedToolCalls")
    # planning side
    path_arrow(s, [(158, 572), (158, 596)])
    elabel(s, 224, 584, "resolve(modelName)")
    path_arrow(s, [(158, 656), (158, 680)])
    elabel(s, 232, 668, "factory.create(modelName)")
    path_arrow(s, [(158, 740), (158, 752), (480, 752), (480, 740)])
    elabel(s, 319, 746, "builds the clients Turn talks to")
    path_arrow(s, [(250, 572), (250, 584), (480, 584), (480, 596)])
    elabel(s, 365, 578, "Turn.runStreaming")
    path_arrow(s, [(624, 626), (641, 626), (641, 710), (624, 710)])
    elabel(s, 641, 668, "the LLMClient interface")
    path_arrow(s, [(250, 572), (250, 584), (319, 584), (319, 794), (302, 794)])
    elabel(s, 319, 758, "prompt, skills, recall")
    # execution side
    path_arrow(s, [(794, 572), (794, 596)])
    elabel(s, 862, 584, "toolRouter.execute(...)")
    path_arrow(s, [(794, 656), (794, 680)])
    elabel(s, 868, 668, "registry.get(name)")
    path_arrow(s, [(794, 740), (794, 764)])
    elabel(s, 868, 752, "BrowserScriptTool invokes")
    path_arrow(s, [(760, 572), (760, 584), (649, 584), (649, 794), (624, 794)])
    elabel(s, 649, 690, "writes calls + outputs")
    s.text(480, 856, "Not drawn: the factory refuses the local model; LFMLLMClient is built directly in SessionLlmBootstrapper.",
           14, fill="#37485a")
    s.text(480, 876, "The browser socket lives in a Shizuku-spawned shell process, hard-wired to Chrome's devtools socket.",
           14, fill="#37485a")
    return s


# ------------------------------------------------------------------ 4
def androidharness_rel():
    s = SVG(960, 700)
    header(s, "ANDROIDHARNESS: WHO CALLS WHOM",
           "A composition root over two hubs: RunManager schedules, AgentEngine executes, "
           "and neither does the other's job.")
    R = [100, 192, 284, 376, 468, 560]
    C = [14, 336, 658]
    W, H = 288, 64
    node(s, C[0], R[0], W, H, "MainActivity", "renders the shell, calls nothing deep", "face")
    node(s, C[1], R[0], W, H, "HarnessApp.AppContainer", "COMPOSITION ROOT: builds everything", "found")
    node(s, C[2], R[0], W, H, "ui/chat: ChatViewModel", "starts runs, reads run state", "face")
    node(s, C[0], R[1], W, H, "data/ repositories", "ProviderRepository, SessionRepository", "supply")
    node(s, C[1], R[1], W, H, "agent/RunManager", "CONTROL PLANE: lifecycle, keys, writes", "brain")
    node(s, C[2], R[1], W, H, "tools/mcp/McpManager", "fetches run-scoped MCP tools", "hands")
    node(s, C[0], R[2], W, H, "llm/FallbackProvider", "the provider choke point", "prov")
    node(s, C[1], R[2], W, H, "agent/AgentEngine", "DATA PLANE: the turn loop, 2,915 lines", "brain")
    node(s, C[2], R[2], W, H, "skills/SkillStore", "the prompt catalog, from assets/skills", "brain")
    node(s, C[0], R[3], W, H, "llm/ProviderFactory", "create(config), rebuilt per attempt", "prov")
    node(s, C[1], R[3], W, H, "tools/ToolRegistry", "name lookup, then tool.execute", "hands")
    node(s, C[2], R[3], W, H, "repomap/RepoMapCache", "read by the engine only, capped at 10K chars", "supply")
    node(s, C[0], R[4], W, H, "concrete providers", "Anthropic, OpenAiCompat, Gemini, Harness...", "prov")
    node(s, C[1], R[4], W, H, "tool families", "File, Git, GitHub, Browser, AppSettings, plugins", "hands")
    node(s, C[2], R[4], W, H, "browser/BrowserController", "tools and chat preview share one controller", "engine")
    node(s, C[0], R[5], W, H, "provider APIs + free shelf", "Anthropic, OpenAI-style, Kilo, Pollinations", "engine")
    node(s, C[1], R[5], W, H, "data/env + workspace", "LinuxEnvironment, ShellTierRouter, WorkspaceFs", "engine")
    node(s, C[2], R[5], W, H, "Room DB + DataStore", "harness.db, settings, checkpoints", "supply")
    # edges
    path_arrow(s, [(302, 132), (336, 132)])
    elabel(s, 319, 124, "container")
    path_arrow(s, [(480, 164), (480, 192)], dash="6 4")
    elabel(s, 556, 178, "constructs")
    path_arrow(s, [(560, 164), (560, 178), (641, 178), (641, 316), (624, 316)], dash="6 4")
    elabel(s, 641, 282, "ToolRegistry.default(...)")
    path_arrow(s, [(658, 140), (649, 140), (649, 214), (624, 214)])
    elabel(s, 649, 180, "startRun(...)")
    path_arrow(s, [(480, 256), (480, 284)])
    elabel(s, 430, 270, "engine.run(...)")
    path_arrow(s, [(336, 224), (302, 224)])
    elabel(s, 319, 216, "resolve config + keys")
    path_arrow(s, [(624, 224), (658, 224)])
    elabel(s, 636, 216, "activeTools per run")
    path_arrow(s, [(794, 256), (794, 270), (520, 270), (520, 284)])
    elabel(s, 657, 264, "extraTools merged into the registry")
    path_arrow(s, [(400, 348), (400, 362), (158, 362), (158, 376)])
    elabel(s, 279, 356, "providerFactory(config)")
    path_arrow(s, [(158, 440), (158, 468)])
    elabel(s, 226, 454, "factory(config) per attempt")
    path_arrow(s, [(158, 532), (158, 560)])
    elabel(s, 232, 546, "HTTPS, incl. the free shelf")
    path_arrow(s, [(480, 348), (480, 376)])
    elabel(s, 548, 362, "registry.get(name)")
    path_arrow(s, [(480, 440), (480, 468)])
    elabel(s, 548, 454, "default() registers them")
    path_arrow(s, [(480, 532), (480, 560)])
    elabel(s, 548, 546, "ShellTool(linuxEnv, shellRouter)")
    path_arrow(s, [(624, 500), (658, 500)])
    elabel(s, 637, 492, "Browser*Tool")
    path_arrow(s, [(400, 532), (400, 546), (319, 546), (319, 592), (336, 592)])
    elabel(s, 326, 568, "ToolContext.workspace")
    path_arrow(s, [(624, 300), (633, 300), (633, 316), (658, 316)])
    elabel(s, 641, 308, "catalog()")
    path_arrow(s, [(624, 332), (649, 332), (649, 408), (658, 408)])
    elabel(s, 649, 372, "getMap, sole reader")
    path_arrow(s, [(158, 256), (158, 270), (311, 270), (311, 638), (794, 638), (794, 624)])
    elabel(s, 550, 632, "addMessage, settings, checkpoints")
    s.text(480, 686, "Not drawn: FallbackProvider imports five helpers back from agent/, so the llm package is not a leaf.",
           14, fill="#37485a")
    return s


BUILDERS = [
    ("anythingllm-rel.svg", anythingllm_rel),
    ("pocketpal-rel.svg", pocketpal_rel),
    ("closepaw-rel.svg", closepaw_rel),
    ("androidharness-rel.svg", androidharness_rel),
]


# ------------------------------------------------------------------ 5
def operit_rel():
    s = SVG(960, 724)
    header(s, "OPERIT: WHO CALLS WHOM",
           "A star at build time, two singletons at run time: the app module depends on "
           "every engine module, and inside the app everything funnels through two hubs.")
    W, H = 288, 60
    node(s, 14, 100, 300, H, ":app module", "the whole product, com.ai.assistance.operit", "found")
    node(s, 658, 100, W, H, ":mmd :fbx :dragonbones", "avatar modules, renderers live in core/avatar", "found")
    mods = [(14, ":llama", "llama.cpp JNI session"), (196, ":mnn", "Alibaba MNN session"),
            (378, ":terminal", "declared, empty in this tree"), (560, ":quickjs", "JS engine, app package"),
            (742, ":showerclient", "virtual display client")]
    mw = {14: 170, 196: 170, 378: 170, 560: 170, 742: 204}
    for x, t, sub in mods:
        node(s, x, 188, mw[x], 56, t, sub, "engine")
    s.line(164, 160, 164, 170, stroke=EDGE, sw=1.7)
    s.line(99, 170, 844, 170, stroke=EDGE, sw=1.7)
    for cx in (99, 281, 463, 645, 844):
        s.arrow(cx, 170, cx, 188, stroke=EDGE, sw=1.7)
    elabel(s, 480, 164, "implementation(project(...)) in app/build.gradle.kts")
    path_arrow(s, [(314, 130), (658, 130)])
    elabel(s, 486, 122, "core/avatar renderers import them")
    R = [292, 384, 488, 592]
    C = [14, 336, 658]
    node(s, C[0], R[0], W, H, "ui/ ChatViewModel + services", "main chat and the floating window", "face")
    node(s, C[1], R[0], W, H, "services/ChatServiceCore", "one core shared by both chat surfaces", "brain")
    node(s, C[2], R[0], W, H, "core/chat AIMessageManager", "memory, token limits, stream cutting", "brain")
    node(s, C[0], R[1], W, H, "api/chat EnhancedAIService", "SINGLETON: holds both choke points", "prov")
    node(s, C[1], R[1], W, H, "enhance/MultiServiceManager", "api/chat/enhance: rounds services, sticks per round", "prov")
    node(s, C[2], R[1], W, H, "llmprovider/AIServiceFactory", "api/chat/llmprovider: builds the provider per config", "prov")
    node(s, C[0], R[2], W, H, "core/tools AIToolHandler", "SINGLETON: 30+ getInstance call sites", "hands")
    node(s, C[1], R[2], W, H, "LlamaProvider + MNNProvider", "llmprovider doors into the engines", "prov")
    node(s, C[2], R[2], W, H, "core/tools ToolRegistration", "registerAllTools wires the families", "hands")
    node(s, C[0], R[3], W, H, "core/tools/packTool PackageManager", "lazy MCP + Skill package activation", "hands")
    node(s, C[1], R[3], W, H, ":llama LlamaSession / :mnn MNNLlmSession", "the engine modules' entry points", "engine")
    node(s, C[2], R[3], W, H, "data/ repositories + preferences", "ChatHistoryManager, MemoryRepository", "supply")
    path_arrow(s, [(302, 322), (336, 322)])
    elabel(s, 317, 300, "chatCore")
    path_arrow(s, [(158, 292), (158, 280), (794, 280), (794, 292)])
    elabel(s, 480, 274, "summarizeMemory")
    path_arrow(s, [(336, 322), (319, 322), (319, 414), (302, 414)])
    elabel(s, 319, 368, "AttachmentDelegate")
    path_arrow(s, [(700, 352), (700, 364), (200, 364), (200, 384)])
    elabel(s, 450, 358, "sendMessage(...)")
    path_arrow(s, [(302, 414), (336, 414)])
    path_arrow(s, [(624, 414), (658, 414)])
    elabel(s, 641, 397, "createService")
    path_arrow(s, [(794, 444), (794, 456), (480, 456), (480, 488)])
    elabel(s, 637, 450, "when (ApiProviderType)")
    path_arrow(s, [(480, 548), (480, 592)])
    elabel(s, 480, 570, "LlamaSession.create / MNNLlmSession.create")
    path_arrow(s, [(158, 444), (158, 488)])
    elabel(s, 158, 466, "AIToolHandler.getInstance")
    path_arrow(s, [(158, 548), (158, 560), (794, 560), (794, 548)])
    elabel(s, 480, 554, "registerAllTools")
    path_arrow(s, [(120, 548), (120, 592)])
    elabel(s, 170, 578, "getOrCreatePackageManager")
    path_arrow(s, [(658, 322), (641, 322), (641, 468), (200, 468), (200, 488)])
    elabel(s, 420, 462, "getInstance in initialize()")
    path_arrow(s, [(820, 548), (820, 592)])
    elabel(s, 820, 570, "MemoryQueryToolExecutor")
    s.text(480, 680, "Reverse edge: :showerclient runs shell commands by calling back into :app through an injected ShellRunner,",
           14, fill="#37485a")
    s.text(480, 700, "set at startup in OperitApplication. Voice and speech factories are called from services and UI, not the chat chain.",
           14, fill="#37485a")
    return s


# ------------------------------------------------------------------ 6
def openghost_rel():
    s = SVG(960, 770)
    header(s, "OPENGHOST: WHO CALLS WHOM",
           "A flat web with two choke points: load order in the page, and one bridge "
           "object between the page and the main process.")
    s.text(14, 88, "RENDERER (the page): no imports, files meet as globals on window", 13,
           bold=True, fill=MUTED, anchor="start")
    W, H = 288, 58
    R = [104, 196, 288, 380]
    C = [14, 336, 658]
    node(s, C[0], R[0], W, H, "index.html", "loads about 145 scripts in order", "found")
    node(s, C[1], R[0], W, H, "script.js", "UI wiring only, runs near last", "brain")
    node(s, C[2], R[0], W, H, "chat.js", "THE agent hub, 6,650 lines", "brain")
    node(s, C[0], R[1], W, H, "agent-prompt.js", "builds the prompt", "brain")
    node(s, C[1], R[1], W, H, "agent-plan.js", "a pure state machine, calls nobody", "brain")
    node(s, C[2], R[1], W, H, "agent-tools.js", "tool schemas, run, needsApproval", "hands")
    node(s, C[0], R[2], W, H, "approval-card.js + ask-card.js", "chat.js renders them and awaits the choice", "face")
    node(s, C[1], R[2], W, H, "providers.js", "every model call starts here", "prov")
    node(s, C[2], R[2], W, H, "deepseek.js", "the one direct fetch from the page", "prov")
    node(s, C[0], R[3], W, H, "markdown.js + stream-view.js", "answer rendering", "face")
    node(s, C[1], R[3], W, H, "diagram.js", "the drawing engine, 7,848 lines", "face")
    node(s, C[2], R[3], W, H, "memory.js + library.js", "both persist through ChatStore", "supply")
    node(s, C[1], 472, W, H, "chat-store.js", "19 lines: IPC store, or localStorage off Electron", "supply")
    node(s, C[1], 564, W, H, "desktop/preload.js", "contextBridge: window.openghost, the only door", "found")
    s.rect(330, 634, 300, 17, "#ffffff", "none", 0, 2, opacity=0.95)
    s.text(480, 647, "MAIN PROCESS (desktop/): one hub in main.js", 13, bold=True,
           fill=MUTED, anchor="middle")
    node(s, C[0], 656, W, H, "desktop/main.js", "requires about 20 modules, every ipcMain channel", "found")
    node(s, C[1], 656, W, H, "desktop/llm.js", "the ENGINES map: openai, anthropic, copilot...", "prov")
    node(s, C[2], 656, W, H, "desktop/tools.js", "Tools.runTool does the real work", "hands")
    path_arrow(s, [(158, 162), (158, 170), (794, 170), (794, 162)])
    elabel(s, 250, 164, "script order is the dependency order")
    path_arrow(s, [(624, 133), (658, 133)])
    elabel(s, 641, 125, "new Chat({...})")
    path_arrow(s, [(336, 140), (319, 140), (319, 501), (336, 501)])
    elabel(s, 319, 262, "new Library(ChatStore)")
    path_arrow(s, [(680, 162), (280, 196)])
    path_arrow(s, [(730, 162), (540, 196)])
    path_arrow(s, [(794, 162), (794, 196)])
    elabel(s, 794, 179, "AgentTools.run")
    path_arrow(s, [(700, 162), (700, 182), (7, 182), (7, 317), (14, 317)])
    elabel(s, 520, 176, "chat.js renders ApprovalCard + AskCard")
    path_arrow(s, [(658, 145), (641, 145), (641, 317), (624, 317)])
    elabel(s, 641, 370, "Providers.stream / complete")
    path_arrow(s, [(624, 317), (658, 317)])
    elabel(s, 641, 309, "deepseek only")
    path_arrow(s, [(336, 330), (319, 330), (319, 593), (336, 593)])
    elabel(s, 319, 460, "window.openghost.llm")
    path_arrow(s, [(794, 254), (794, 262), (653, 262), (653, 593), (624, 593)])
    elabel(s, 653, 460, "window.openghost.tools")
    path_arrow(s, [(794, 438), (794, 446), (480, 446), (480, 472)])
    elabel(s, 637, 440, "write(KEY, data)")
    path_arrow(s, [(480, 530), (480, 564)])
    elabel(s, 480, 547, "store IPC or localStorage")
    path_arrow(s, [(302, 409), (336, 409)])
    elabel(s, 319, 401, "data-diagram")
    path_arrow(s, [(400, 622), (400, 630), (158, 630), (158, 656)])
    elabel(s, 279, 624, "ipcMain.handle")
    path_arrow(s, [(480, 622), (480, 656)])
    path_arrow(s, [(560, 622), (560, 630), (794, 630), (794, 656)])
    elabel(s, 677, 624, "tool:run")
    path_arrow(s, [(302, 685), (336, 685)])
    elabel(s, 319, 677, "LLM.register")
    path_arrow(s, [(158, 714), (158, 722), (794, 722), (794, 714)])
    elabel(s, 480, 716, "Tools.runTool")
    s.text(480, 752, "Not drawn: script.js never calls Providers, AgentPlan, or Diagram; chat.js is the only file that connects them.",
           14, fill="#37485a")
    return s


# ------------------------------------------------------------------ 7
def paddler_rel():
    s = SVG(960, 580)
    header(s, "PADDLER: WHO CALLS WHOM",
           "A vocabulary hub under an assembler: one crate defines every wire message, "
           "and at runtime the agents dial out to the balancer.")
    R = [100, 192, 284, 376, 468]
    C = [14, 336, 658]
    W, H = 288, 60
    node(s, C[0], R[0], W, H, "paddler_cli", "the only binary in the workspace", "found")
    node(s, C[1], R[0], W, H, "paddler_bootstrap", "assembles every service bundle", "found")
    node(s, C[2], R[0], W, H, "external OpenAI clients", "anything that speaks the OpenAI shape", "engine")
    node(s, C[0], R[1], W, H, "paddler_balancer_openai_service", "the /v1/chat/completions door", "prov")
    node(s, C[1], R[1], W, H, "paddler_balancer", "the balancer core", "prov")
    node(s, C[2], R[1], W, H, "paddler_balancer_typesafe_service", "the typed door", "prov")
    node(s, C[0], R[2], W, H, "paddler_client", "the native client library", "prov")
    node(s, C[1], R[2], W, H, "paddler_balancer_state_database", "stores exactly one thing: desired state", "supply")
    node(s, C[2], R[2], W, H, "dashboard assets", "a build-time dependency only", "supply")
    node(s, C[0], R[3], W, H, "paddler_agent", "the node agent library", "brain")
    node(s, C[1], R[3], W, H, "paddler_messaging", "THE HUB: all wire vocabulary, about 36 dependents", "found")
    node(s, C[2], R[3], W, H, "paddler_agent_decision", "slot decisions", "brain")
    node(s, C[0], R[4], W, H, "paddler_agent_runtime", "runs the model in-process", "brain")
    node(s, C[1], R[4], W, H, "llama.cpp (linked)", "llama-cpp-backend 0.31, no server process", "engine")
    node(s, C[2], R[4], W, H, "agent satellite crates", "status, text-generation, embeddings", "brain")
    path_arrow(s, [(302, 130), (336, 130)])
    elabel(s, 319, 122, "run()")
    path_arrow(s, [(480, 160), (480, 192)])
    path_arrow(s, [(400, 160), (400, 168), (158, 168), (158, 192)])
    elabel(s, 158, 180, "balancer_http_listeners")
    path_arrow(s, [(794, 160), (794, 176), (250, 176), (250, 192)])
    elabel(s, 522, 170, "POST /v1/chat/completions")
    path_arrow(s, [(302, 222), (336, 222)])
    elabel(s, 319, 236, "depends on the core")
    path_arrow(s, [(658, 222), (624, 222)])
    elabel(s, 641, 236, "depends on the core")
    path_arrow(s, [(480, 252), (480, 284)])
    elabel(s, 480, 268, "desired state")
    path_arrow(s, [(560, 252), (560, 260), (794, 260), (794, 284)], dash="6 4")
    elabel(s, 677, 254, "build.rs only")
    path_arrow(s, [(158, 284), (158, 276), (480, 276), (480, 252)])
    elabel(s, 319, 270, "inference WebSocket + HTTP health")
    path_arrow(s, [(250, 376), (250, 368), (319, 368), (319, 222), (336, 222)])
    path_arrow(s, [(336, 230), (327, 230), (327, 384), (302, 384)])
    elabel(s, 323, 362, "agents dial OUT; the balancer relays back")
    path_arrow(s, [(302, 406), (336, 406)])
    elabel(s, 319, 398, "socket messages")
    path_arrow(s, [(158, 344), (158, 352), (480, 352), (480, 376)])
    elabel(s, 400, 346, "inference_client messages")
    path_arrow(s, [(158, 436), (158, 468)])
    elabel(s, 170, 452, "runtime runs the model")
    path_arrow(s, [(302, 498), (336, 498)])
    elabel(s, 319, 490, "llama-cpp-2 FFI")
    path_arrow(s, [(794, 436), (794, 444), (480, 444), (480, 468)])
    elabel(s, 637, 438, "Cargo dep")
    path_arrow(s, [(200, 436), (200, 452), (794, 452), (794, 468)])
    elabel(s, 497, 446, "the agent depends on them")
    path_arrow(s, [(520, 252), (520, 260), (649, 260), (649, 406), (624, 406)])
    elabel(s, 649, 330, "wire types")
    s.text(480, 556, "Only one binary exists: paddler_cli. Everything else is a library crate, assembled by paddler_bootstrap.",
           14, fill="#37485a")
    return s


# ------------------------------------------------------------------ 8
def rustingstrata_rel():
    s = SVG(960, 676)
    header(s, "RUSTINGSTRATA: WHO CALLS WHOM",
           "One hub file over a clean data spine: the GGUF flows down through model and "
           "GPU forward, but nearly every road starts in main.rs.")
    R = [100, 192, 284, 376, 468, 560]
    C = [14, 336, 658]
    W, H = 288, 60
    node(s, C[0], R[0], W, H, "src/lib.rs", "declares nearly every module", "found")
    node(s, C[1], R[0], W, H, "src/main.rs", "THE HUB: CLI, HTTP loop, dispatch, 9,050 lines", "found")
    node(s, C[2], R[0], W, H, "src/serve.rs", "helpers only: NOT the server", "engine")
    node(s, C[0], R[1], W, H, "src/gguf.rs", "opens the file: metadata + tensor map", "supply")
    node(s, C[1], R[1], W, H, "src/model.rs", "the CPU forward, wraps &Gguf", "engine")
    node(s, C[2], R[1], W, H, "src/gpu_model.rs", "the GPU forward, wraps the CPU Model", "engine")
    node(s, C[0], R[2], W, H, "src/weights.rs", "dequantizes on demand", "supply")
    node(s, C[1], R[2], W, H, "src/ops.rs + quant/", "the math pieces, and the real Sampler", "engine")
    node(s, C[2], R[2], W, H, "src/backend.rs", "the Backend trait + open(kind)", "prov")
    node(s, C[0], R[3], W, H, "cuda/ vulkan/ hip/", "three impls of the trait; hip borrows cuda", "prov")
    node(s, C[1], R[3], W, H, "src/cpu_worker + cpu_moe", "the experts that run on the CPU", "engine")
    node(s, C[2], R[3], W, H, "src/expert_cache", "the MoE expert cache", "engine")
    node(s, C[0], R[4], W, H, "model family folders", "deepseek, glm, gemma4, hy4, +4 more", "brain")
    node(s, C[1], R[4], W, H, "deepseek/mat.rs", "the families' shared GPU layer", "engine")
    node(s, C[2], R[4], W, H, "src/config.rs", "the OWN_ARCHS architecture registry", "found")
    node(s, C[0], R[5], W, H, "src/tokenizer + sampling", "called by main.rs only", "brain")
    node(s, C[1], R[5], W, H, "hf / update / mcp modules", "extras, called only from main.rs", "found")
    node(s, C[2], R[5], W, H, "src/chat.rs + chats.rs", "templates + saved-chat routes, wired by main", "face")
    path_arrow(s, [(336, 130), (302, 130)])
    elabel(s, 319, 122, "use rusting_strata::")
    path_arrow(s, [(624, 130), (658, 130)])
    elabel(s, 641, 122, "Own closure type")
    path_arrow(s, [(400, 160), (400, 172), (158, 172), (158, 192)])
    elabel(s, 158, 182, "Gguf::open first")
    path_arrow(s, [(302, 222), (336, 222)])
    elabel(s, 319, 214, "the &Gguf handover")
    path_arrow(s, [(480, 160), (480, 192)])
    elabel(s, 480, 176, "Model::load + Runner")
    path_arrow(s, [(170, 284), (170, 252)])
    elabel(s, 170, 268, "borrows &Gguf")
    path_arrow(s, [(420, 252), (420, 260), (200, 260), (200, 284)])
    elabel(s, 310, 254, "Weights::new_with_aux")
    path_arrow(s, [(480, 252), (480, 284)])
    elabel(s, 480, 268, "ops:: pieces")
    path_arrow(s, [(658, 214), (624, 214)])
    elabel(s, 641, 206, "wraps &Model")
    path_arrow(s, [(794, 252), (794, 284)])
    elabel(s, 794, 268, "Box<dyn Backend>")
    path_arrow(s, [(700, 344), (700, 352), (158, 352), (158, 376)])
    elabel(s, 429, 346, "open(kind) picks one")
    path_arrow(s, [(336, 238), (327, 238), (327, 406), (336, 406)])
    elabel(s, 327, 320, "cpu_moe")
    path_arrow(s, [(658, 238), (653, 238), (653, 406), (624, 406)])
    elabel(s, 649, 420, "CpuWorker")
    path_arrow(s, [(946, 222), (953, 222), (953, 406), (946, 406)])
    elabel(s, 898, 368, "ExpertCache::new")
    path_arrow(s, [(560, 160), (560, 168), (641, 168), (641, 490), (302, 490)])
    elabel(s, 641, 330, "arch match")
    path_arrow(s, [(302, 498), (336, 498)])
    elabel(s, 319, 490, "shared GPU layer")
    path_arrow(s, [(302, 475), (319, 475), (319, 230), (250, 230), (250, 252)])
    elabel(s, 319, 360, "every family reads &Gguf")
    path_arrow(s, [(360, 160), (360, 166), (311, 166), (311, 590), (302, 590)])
    elabel(s, 311, 544, "Tokenizer::from_gguf")
    path_arrow(s, [(440, 160), (440, 176), (633, 176), (633, 590), (624, 590)])
    elabel(s, 633, 264, "hf, update, mcp: main only")
    s.text(480, 648, "Not drawn: chat.rs and chats.rs are wired into main's HTTP loop; kv_turbo.rs is declared in lib.rs but has no callers.",
           14, fill="#37485a")
    return s


BUILDERS += [
    ("operit-rel.svg", operit_rel),
    ("openghost-rel.svg", openghost_rel),
    ("paddler-rel.svg", paddler_rel),
    ("rustingstrata-rel.svg", rustingstrata_rel),
]


if __name__ == "__main__":
    outdir = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
    os.makedirs(outdir, exist_ok=True)
    for name, fn in BUILDERS:
        svg = fn()
        svg.render(os.path.join(outdir, name))
        print("wrote", name, svg.w, "x", svg.h)
