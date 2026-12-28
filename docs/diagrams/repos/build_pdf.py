#!/usr/bin/env python3
"""Builds Repo-Diagrams-2026-12-15.pdf from the SVGs in this folder.

One section per repo: module map first, caption after. Liberation Serif
body like the harness plan PDF. Run with the pdfenv python:
  ~/.pdfenv/bin/python build_pdf.py
"""
import html
import os
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
OUT = os.path.expanduser("~/workspace/your_files/Repo-Diagrams-2026-12-15.pdf")

SECTIONS = [
    {
        "name": "AnythingLLM Mobile",
        "what": "The friendly front door: a phone chat app whose models can live anywhere.",
        "source": "Source: local clone at ~/workspace/phone-agent-rust/source/anythingllm-mobile, tree read 2026-12-15.",
        "figs": [("anythingllm-mobile.svg", "Figure 1. AnythingLLM Mobile, the module map.")],
        "caption": (
            "AnythingLLM Mobile is a React Native app organized the standard way: screens and "
            "components on top, state in two small stores, and almost everything else in folders "
            "under src/utils. The providers are folders too (AiProviders, anthropic, chatgpt, openai), but "
            "they sit inside utils next to the PDF parser and the text splitter, so there is no "
            "provider layer you can point at. The grain is fine, 367 TypeScript files in src, tests left out, with one "
            "component per folder, and nothing in the tree looks like a monolith. The honest take "
            "for our harness: copy its friendly front door, not its plumbing. Our 16-cloud-brain "
            "exists so providers get one named door instead of a corner of a utils folder."
        ),
    },
    {
        "name": "PocketPal AI",
        "what": "The local-model workshop: the fullest phone GGUF app of the set.",
        "source": "Source: local clone at ~/workspace/phone-agent-rust/source/pocketpal-ai, tree read 2026-12-15.",
        "figs": [("pocketpal-ai.svg", "Figure 2. PocketPal AI, the module map.")],
        "caption": (
            "PocketPal is the fullest local-model app of the set, 886 TypeScript files in src "
            "with tests left out, and the most "
            "conventionally layered: api at the bottom, services above it, MobX stores one per "
            "domain, then screens and components. The local engine is one door among several, "
            "reached through api/completionEngines and api/llamaServer, and the app can even run "
            "its own local API server for other apps. The grain is fine in most of it; stores, "
            "services, and components are each one job per file or folder, with a few heavy "
            "files of its own (its ModelStore.ts runs 4,262 lines). For our work it is the "
            "proof that a phone-local model app can be a full product, and its store-per-domain "
            "split maps cleanly onto our crate-per-module rule. Its scale is also the warning: "
            "this is what years of features look like, so our phases stay small."
        ),
    },
    {
        "name": "ClosePaw",
        "what": "The hands: a Kotlin agent that operates other apps on the phone.",
        "source": "Source: local clone at ~/workspace/phone-agent-rust/source/closepaw, tree read 2026-12-15.",
        "figs": [("closepaw.svg", "Figure 3. ClosePaw, the module map.")],
        "caption": (
            "ClosePaw is a single-module Kotlin app with one package per job under ai.closepaw, "
            "and the agent is split the way our own plan splits it: a planning phase runner, an "
            "execution phase runner, and a turn runner over both. Providers hide behind "
            "LLMClientFactory, with named clients for on-device LFM models and for each cloud "
            "door, and the app's skills ship as assets, one folder per target app. The grain is "
            "the finest of the Android apps here: 376 Kotlin files in the app source and none "
            "over about 970 lines. "
            "It is the closest cousin to our hands work, and its phase split and per-app skill "
            "folders are worth stealing outright. The difference is emphasis: its client "
            "factory gives cloud and on-device clients equal standing, while our plan puts "
            "the local model first and the cloud behind it."
        ),
    },
    {
        "name": "AndroidHarness",
        "what": "The full harness: a coding agent that lives on the phone.",
        "source": "Source: local clone at ~/workspace/phone-agent-rust/source/androidharness, tree read 2026-12-15.",
        "figs": [
            ("androidharness-map.svg", "Figure 4. AndroidHarness, the module map."),
            ("androidharness-flow.svg", "Figure 5. AndroidHarness, how one request is assembled."),
        ],
        "caption": (
            "AndroidHarness is one Kotlin app, package per job, but the center of gravity sits in "
            "a few very large files: AgentEngine.kt at 2,915 lines assembles every request, and "
            "ChatScreen.kt is bigger still at 3,677. Tools are one file per family under a single "
            "registry, providers are one file per provider in llm/, and a fallback chain walks "
            "backup models when a call fails. The second diagram shows why its context is so "
            "heavy: every request is assembled fresh from six blocks, and the tool schemas alone "
            "run to thousands of tokens. The tool counts and token figures in Figure 5 come "
            "from our source autopsy of the app the same day: the prompt blocks measured in "
            "the Kotlin source and estimated with the app's own characters-divided-by-four "
            "method, landing on the 23.1K the app itself displays; the full breakdown is "
            "written up in the harness plan's context budget section (docs/HARNESS-PLAN.md). "
            "The grain is mixed, many files but a heavy center, and "
            "that is exactly the shape our tiny-file rule and our context budget caps were "
            "written against. Study the assembly; do not copy its size."
        ),
    },
    {
        "name": "Operit",
        "what": "The maximalist: a phone agent with its own engines, terminal, and avatar.",
        "source": "Source: GitHub tree read 2026-12-15 (AAswordman/Operit, fresh shallow clone at commit a3613c8).",
        "figs": [("operit.svg", "Figure 6. Operit, the module map.")],
        "caption": (
            "Operit is a Gradle multi-module monorepo: the inference engines are their own "
            "modules (:llama and :mnn), joined by :terminal, :quickjs, :showerclient, and three "
            "avatar modules, while the product itself lives in :app under com.ai.assistance.operit. "
            "Inside the app it is package per job, tools are subpackaged by family (mcp, skill, "
            "javascript, system), and speech and voice are one file per provider, thirteen of them. "
            "The grain is fine, but the whole is enormous, a 242 MB clone, git data and all, with bundled helper "
            "APKs in its assets. For our harness it validates two choices: engines behind their "
            "own module seam, and tool families as packages. It is also the cautionary tale for "
            "scope: everything here is impressive, and almost none of it is small."
        ),
    },
    {
        "name": "OpenGhost",
        "what": "The desktop agent: plain JavaScript on Electron, no framework.",
        "source": "Source: GitHub tree read 2026-12-15 (ANDRETRIPOL/OpenGhost, fresh shallow clone at commit 1c0dc6f).",
        "figs": [("openghost.svg", "Figure 7. OpenGhost, the module map.")],
        "caption": (
            "OpenGhost is an Electron desktop app that puts its code almost entirely flat: 148 plain "
            "JavaScript files sit flat at the repo root, one file per UI piece or feature, with "
            "families held together by filename prefixes like calendar-, settings-, and diagram-. "
            "The only folders at its top level hold the desktop process, tests, sounds, "
            "images, and site and brand material. "
            "The Electron main process is the one organized part, a desktop/ folder with a file "
            "for each job (main.js, llm.js, browser.js, and keys.js among them). The grain is tiny files with almost no "
            "directory structure, which works right up until you have to find something. The "
            "honest take: this is the counterexample we keep on the wall. Small files alone are "
            "not modularity; without the grid and the map, 148 tidy files are still a junk drawer."
        ),
    },
    {
        "name": "Paddler",
        "what": "The server fleet: a Rust load balancer and agent system for llama.cpp.",
        "source": "Source: GitHub tree read 2026-12-15 (intentee/paddler, fresh shallow clone at commit a15ba01).",
        "figs": [("paddler.svg", "Figure 8. Paddler, the module map.")],
        "caption": (
            "Paddler is a Rust workspace of 57 crates laid flat at the repo root, one "
            "crate per job, with families by prefix: the paddler_agent crates run models on each "
            "node, the paddler_balancer crates share them out, and small shared crates carry one "
            "tool each. Fourteen of its thirty-five working crates carry a sibling crate for "
            "their tests, and shared fixtures get crates of their own, so testing is built in "
            "the same modular shape. Measured by crate count and file size, the "
            "grain is the finest in this whole set, finer than our own twenty-one-crate "
            "workspace, and it shows "
            "the shape scales to about 890 Rust files without a monolith forming. Its split is "
            "the server-side mirror of ours: their agent and balancer are our inference door and "
            "router, grown up and living on servers."
        ),
    },
    {
        "name": "RustingStrata",
        "what": "The pure Rust engine: GGUF inference with no ggml and no C++ build step.",
        "source": "Source: GitHub tree read 2026-12-15 (RustingStudio/RustingStrata, fresh shallow clone at commit 2f8684a).",
        "figs": [("rustingstrata.svg", "Figure 9. RustingStrata, the module map.")],
        "caption": (
            "RustingStrata is a single Rust crate whose src mixes about 30 flat module files with "
            "folders for the three GPU backends (cuda, vulkan, hip) and one folder per model "
            "family (deepseek, glm, gemma4, and five more). The seams are in the right places, "
            "but the load-bearing files are huge: main.rs is 9,050 lines and gpu_model.rs is "
            "6,301, so the crate is folder-modular and file-monolithic at the same time. Docs are "
            "its quiet strength, one file per topic in docs/. For our work the verdict stands: if "
            "Strata ever earns a place, it gets driven through our engine seam like llama.cpp "
            "does. We would copy its backend and family folders, never its file sizes."
        ),
    },
]


def build_html():
    parts = ["""<!DOCTYPE html>
<html><head><meta charset="utf-8">
<style>
@page { size: Letter; margin: 0.7in 0.75in; }
body { font-family: "Liberation Serif", serif; font-size: 11pt; color: #1f2937; }
h1 { font-size: 24pt; margin: 0 0 4pt 0; }
h2 { font-size: 16.5pt; margin: 0 0 2pt 0; }
section { page-break-before: always; }
section.first { page-break-before: auto; }
.what { font-style: italic; color: #45586a; margin: 0 0 2pt 0; }
.source { font-family: "Liberation Sans", sans-serif; font-size: 8.5pt; color: #5b7186; margin: 0 0 10pt 0; }
.figcap { font-family: "Liberation Sans", sans-serif; font-size: 9pt; color: #5b7186; margin: 3pt 0 10pt 0; }
.caption { font-size: 10.8pt; line-height: 1.45; text-align: justify; }
img.diagram { width: 100%; }
.intro { font-size: 11.5pt; line-height: 1.5; }
</style></head><body>
<h1>Repo Diagrams</h1>
<p class="intro">How the eight repos we have been studying are actually organized, drawn as
module maps in the same style as the Phone Agent harness plan figures. Every tile names a
real directory or file from the repo's own tree: the four local clones were read on disk,
and the four GitHub repos were read from fresh shallow clones of their trees, all on
2026-12-15. Under each map is the plain verdict: how it is organized, how fine the grain
runs, and what it means for our harness work. File and line counts cover each app's own
source tree (src for the React Native apps and the Rust engine, app/src/main for the
Android apps), with test folders, test crates, and standalone test files left out, unless
a figure says otherwise. A few working words recur: GGUF is the model file format the
local apps share, MobX is a state-keeping library, MCP is the standard plug shape for
outside tools, and CDP and AIDL are bridges an app uses to drive a browser and to talk
to other apps.</p>
"""]
    for i, sec in enumerate(SECTIONS):
        cls = "first" if i == 0 else ""
        parts.append(f'<section class="{cls}">')
        parts.append(f"<h2>{html.escape(sec['name'])}</h2>")
        parts.append(f'<p class="what">{html.escape(sec["what"])}</p>')
        parts.append(f'<p class="source">{html.escape(sec["source"])}</p>')
        for fname, figcap in sec["figs"]:
            parts.append(f'<img class="diagram" src="{fname}">')
            parts.append(f'<p class="figcap">{html.escape(figcap)}</p>')
        parts.append(f'<p class="caption">{html.escape(sec["caption"])}</p>')
        parts.append("</section>")
    parts.append("</body></html>")
    return "\n".join(parts)


if __name__ == "__main__":
    html_path = os.path.join(HERE, "repo-diagrams.html")
    with open(html_path, "w") as f:
        f.write(build_html())
    os.makedirs(os.path.dirname(OUT), exist_ok=True)
    r = subprocess.run(
        [os.path.expanduser("~/.pdfenv/bin/weasyprint"), html_path, OUT],
        capture_output=True, text=True)
    if r.returncode != 0:
        print(r.stderr[-3000:])
        sys.exit(1)
    print("wrote", OUT)
