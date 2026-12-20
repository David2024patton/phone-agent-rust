#!/usr/bin/env python3
"""Generates the five harness-plan diagrams as standalone SVG files.

One consistent style: dark ink on light fills, Liberation Sans labels,
muted layer colors, dashed outlines for planned modules.
Run: python3 diagrams.py [outdir]
"""
import html
import os
import sys

INK = "#1f2937"
MUTED = "#5b7186"
BORDER = "#5b7186"
FAINT = "#8fa3b5"

# layer palette: (fill, border)
PAL = {
    "face":   ("#e8f0e9", "#4c7a57"),
    "brain":  ("#e9eef7", "#3a6ea5"),
    "hands":  ("#f3ecfa", "#6d5ba8"),
    "prov":   ("#e6f4f6", "#2e7d8c"),
    "supply": ("#fdf3e0", "#a87b2a"),
    "conn":   ("#fdeee6", "#b05f2e"),
    "engine": ("#eceff1", "#546e7a"),
    "found":  ("#f1f1ea", "#77775f"),
}
WARN_FILL, WARN_BORDER = "#fdf0e0", "#b45309"
GREEN_FILL, GREEN_BORDER = "#e6f2e6", "#2e7d32"
AH_FILL, AH_BORDER = "#f9e8e4", "#b04a2e"
OUR_FILL, OUR_BORDER = "#e6f2e6", "#2e7d32"


def esc(s):
    return html.escape(s, quote=True)


class SVG:
    def __init__(self, w, h):
        self.w, self.h = w, h
        self.parts = []

    def rect(self, x, y, w, h, fill, stroke=BORDER, sw=1.4, rx=7, dash=None, opacity=None):
        d = f' stroke-dasharray="{dash}"' if dash else ""
        o = f' opacity="{opacity}"' if opacity is not None else ""
        self.parts.append(
            f'<rect x="{x}" y="{y}" width="{w}" height="{h}" rx="{rx}" '
            f'fill="{fill}" stroke="{stroke}" stroke-width="{sw}"{d}{o}/>')

    def line(self, x1, y1, x2, y2, stroke=MUTED, sw=1.6, dash=None):
        d = f' stroke-dasharray="{dash}"' if dash else ""
        self.parts.append(
            f'<line x1="{x1}" y1="{y1}" x2="{x2}" y2="{y2}" '
            f'stroke="{stroke}" stroke-width="{sw}"{d}/>')

    def arrow(self, x1, y1, x2, y2, stroke=MUTED, sw=1.8):
        self.line(x1, y1, x2, y2, stroke, sw)
        import math
        ang = math.atan2(y2 - y1, x2 - x1)
        L = 9
        for da in (2.75, -2.75):
            self.line(x2, y2, x2 + L * math.cos(ang + da), y2 + L * math.sin(ang + da), stroke, sw)

    def text(self, x, y, s, size=17, bold=False, fill=INK, anchor="middle",
             family="'Liberation Sans','DejaVu Sans',sans-serif", spacing=None, style=""):
        w = ' font-weight="700"' if bold else ""
        a = f' text-anchor="{anchor}"' if anchor != "middle" else ' text-anchor="middle"'
        ls = f' letter-spacing="{spacing}"' if spacing else ""
        st = f' style="{style}"' if style else ""
        self.parts.append(
            f'<text x="{x}" y="{y}" font-family="{family}" font-size="{size}"{w}{a} '
            f'fill="{fill}"{ls}{st}>{esc(s)}</text>')

    def diamond(self, cx, cy, r=7, fill="#e8a33d", stroke="#a87b2a"):
        self.parts.append(
            f'<polygon points="{cx},{cy-r} {cx+r},{cy} {cx},{cy+r} {cx-r},{cy}" '
            f'fill="{fill}" stroke="{stroke}" stroke-width="1.2"/>')

    def render(self, path):
        body = "\n".join(self.parts)
        svg = ('<?xml version="1.0" encoding="UTF-8"?>\n'
               f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {self.w} {self.h}" '
               f'width="{self.w}" height="{self.h}">\n'
               f'<rect x="0" y="0" width="{self.w}" height="{self.h}" fill="#ffffff"/>\n'
               f'{body}\n</svg>\n')
        with open(path, "w") as f:
            f.write(svg)
        return svg


# ---------------------------------------------------------------- diagram 1
def grid_map():
    s = SVG(960, 606)
    s.text(480, 30, "THE SYSTEM AS A GRID", 23, bold=True)
    s.text(480, 55, "Every module is a tile, grouped by layer. One tile, one job; "
                    "tiles talk through defined doors only.", 15.5, fill=MUTED)
    layers = [
        ("FACE", "face", [
            ("Thin Java shell", "UI + platform glue"),
            ("15-pals", "chat home faces"),
            ("05-voice-in", "dictation capture"),
            ("06-voice-out", "spoken answers"),
        ]),
        ("BRAIN", "brain", [
            ("07-agent-loop", "plan, act, verify"),
            ("08-tools-chat", "tools in chat"),
            ("13-skills", "playbooks on demand"),
            ("14-memory", "recall inside budget"),
            ("12-approvals", "the ladder + floor"),
        ]),
        ("HANDS", "hands", [
            ("09-perception", "screen summaries"),
            ("10-actions", "verified gestures"),
            ("11-virtual-display", "background screen"),
        ]),
        ("PROVIDERS", "prov", [
            ("04-inference", "local door (GGUF)"),
            ("16-cloud-brain", "provider system"),
            ("18-provider-router", "seamless failover"),
            ("17-local-api", "localhost server"),
        ]),
        ("SUPPLY", "supply", [
            ("01-config", "every named setting"),
            ("02-model-store", "the model shelf"),
            ("03-downloader", "resumable downloads"),
        ]),
        ("CONNECTORS", "conn", [
            ("19-connector-github", "PLANNED, Phase 11"),
            ("20+ later connectors", "PLANNED, one crate each"),
        ]),
        ("ENGINE", "engine", [
            ("llama.cpp", "the C++ engine library, behind the seam; Rust drives it, never rewrites it"),
        ]),
        ("FOUNDATION", "found", [
            ("shared/diagnostics", "structured logs"),
            ("shared/telemetry", "pulses to our collector"),
            ("shared/lint-gates", "fmt + clippy gates"),
        ]),
    ]
    y = 74
    TX, TW = 138, 814  # tiles area
    for label, key, tiles in layers:
        fill, border = PAL[key]
        n = len(tiles)
        th = 46
        s.rect(6, y, 120, th, "#f7f9fb", FAINT, 1.0, 6)
        s.text(66, y + th / 2 + 5.5, label, 14.5, bold=True, fill="#37485a", spacing="0.5")
        gap = 8
        tw = (TW - gap * (n - 1)) / n
        for i, (name, sub) in enumerate(tiles):
            x = TX + i * (tw + gap)
            planned = sub.startswith("PLANNED")
            s.rect(x, y, tw, th, fill, border, 1.6 if not planned else 1.6,
                   dash="6 4" if planned else None)
            if n == 1:  # engine tile: one line
                s.text(x + tw / 2, y + 29, f"{name}  ·  {sub}", 16, bold=False)
                # bold name part is hard in one text; overlay name bold left-aligned instead
                s.parts.pop()
                s.text(x + 16, y + 29, name, 16.5, bold=True, anchor="start")
                nw = 8.6 * len(name)
                s.text(x + 16 + nw + 10, y + 29, "·  " + sub, 15, anchor="start", fill="#37485a")
            else:
                s.text(x + tw / 2, y + 20, name, 17, bold=True)
                s.text(x + tw / 2, y + 38, sub, 14, fill="#45586a")
        y += th + 10
    s.text(480, y + 12, "Dashed tiles are planned crates, slotted where their phase arrives.",
           14, fill=MUTED)
    return s


# ---------------------------------------------------------------- diagram 2
def roadmap():
    phases = [
        ("0", "Rust parity rebuild", "Everything 0.6.0 does, in Rust", True),
        ("1", "Provider system", "One narrow door to every brain", False),
        ("2", "The router", "Seamless failover across free models", False),
        ("3", "Model library + catalog", "The full shelf, local and cloud", False),
        ("4", "Chat home", "The harness's front room", False),
        ("5", "Agent loop", "Plan, act, verify, repeat", False),
        ("6", "Tools", "Small useful work, draft-don't-send", False),
        ("7", "Approvals", "The safety fence and the ladder", False),
        ("8", "Hands", "See the screen, act one gesture at a time", False),
        ("9", "Memory", "Remembers what David says to remember", False),
        ("10", "Skills", "Playbooks loaded on demand", False),
        ("11", "GitHub connector", "First connector: David's GitHub", False),
        ("12", "Later connectors", "One crate each, in David's order", False),
        ("13", "Voice in and out", "Dictate in, spoken answers out", False),
        ("14", "Cloud brain", "The house server does the heavy thinking", False),
        ("15", "Local API", "An OpenAI-style server on the phone", False),
    ]
    s = SVG(960, 580)
    s.text(480, 28, "THE 16 PHASES, IN ORDER", 22, bold=True)
    bw, bh, gx, gy = 222, 96, 16, 34
    x0, y0 = 8, 48
    centers = []
    for idx, (num, name, goal, running) in enumerate(phases):
        row, col = divmod(idx, 4)
        if row % 2 == 1:
            col = 3 - col  # snake
        x = x0 + col * (bw + gx)
        y = y0 + row * (bh + gy)
        fill, border = (GREEN_FILL, GREEN_BORDER) if running else ("#f2f5f9", BORDER)
        s.rect(x, y, bw, bh, fill, border, 1.8 if running else 1.4)
        s.text(x + bw / 2, y + 22, f"PHASE {num}", 13.5, bold=True, fill=MUTED, spacing="1.5")
        s.text(x + bw / 2, y + 47, name, 17.5, bold=True)
        # wrap goal to <= 30 chars per line, max 2 lines
        words, lines, cur = goal.split(), [], ""
        for wd in words:
            if len(cur) + len(wd) + 1 <= 30:
                cur = (cur + " " + wd).strip()
            else:
                lines.append(cur); cur = wd
        lines.append(cur)
        for li, ln in enumerate(lines[:2]):
            s.text(x + bw / 2, y + 68 + li * 17, ln, 14, fill="#45586a")
        if running:
            # running tag: small pill above box
            s.rect(x + bw - 118, y - 13, 112, 20, GREEN_FILL, GREEN_BORDER, 1.2, 10)
            s.text(x + bw - 62, y + 1.5, "RUNNING NOW", 11.5, bold=True, fill="#2e7d32")
        centers.append((x, y, x + bw, y + bh))
    # arrows along the snake path with gate diamonds
    for idx in range(15):
        x1, y1, x2, y2 = centers[idx]
        nx1, ny1, nx2, ny2 = centers[idx + 1]
        row = idx // 4
        if idx % 4 != 3:  # same row
            if row % 2 == 0:
                ax, ay, bx, by = x2, (y1 + y2) / 2, nx1, (ny1 + ny2) / 2
            else:
                ax, ay, bx, by = x1, (y1 + y2) / 2, nx2, (ny1 + ny2) / 2
            s.arrow(ax, ay, bx, by)
            s.diamond((ax + bx) / 2, ay, 6.5)
        else:  # down to next row
            cx = (x1 + x2) / 2
            s.arrow(cx, y2, cx, ny1)
            s.diamond(cx, (y2 + ny1) / 2, 6.5)
    s.diamond(28, 552, 7)
    s.text(44, 557, "Gate: a phase does not start until the gate before it passes.",
           15, fill="#37485a", anchor="start")
    return s


# ---------------------------------------------------------------- diagram 3
def provider_router():
    s = SVG(960, 608)
    s.text(480, 28, "ONE DOOR TO EVERY BRAIN, AND THE ROUTER", 22, bold=True)
    s.text(140, 62, "PROVIDERS", 14.5, bold=True, fill=MUTED, spacing="1.5")
    provs = [
        ("Local GGUF", "04-inference, on the device"),
        ("Anthropic API", "key held in Android Keystore"),
        ("OpenAI-style API", "any compatible endpoint"),
        ("Kilo free shelf", "keyless, about 200 req/hr per IP"),
        ("Pollinations", "keyless, about 4 req/min per IP"),
    ]
    py, ph, pgap = 76, 62, 12
    door_x, door_y, door_w, door_h = 300, 168, 168, 128
    for i, (name, sub) in enumerate(provs):
        y = py + i * (ph + pgap)
        s.rect(14, y, 226, ph, PAL["prov"][0], PAL["prov"][1], 1.5)
        s.text(127, y + 27, name, 17, bold=True)
        s.text(127, y + 48, sub, 13, fill="#45586a")
        s.arrow(240, y + ph / 2, door_x, door_y + door_h / 2)
    s.rect(door_x, door_y, door_w, door_h, "#e9eef7", PAL["brain"][1], 1.8)
    s.text(door_x + door_w / 2, door_y + 34, "ONE DOOR", 16, bold=True, fill=MUTED, spacing="1")
    s.text(door_x + door_w / 2, door_y + 62, "16-cloud-brain", 18, bold=True)
    s.text(door_x + door_w / 2, door_y + 86, "the provider", 14.5, fill="#45586a")
    s.text(door_x + door_w / 2, door_y + 104, "contract", 14.5, fill="#45586a")
    # router
    rx, ry, rw, rh = 528, 158, 196, 148
    s.rect(rx, ry, rw, rh, "#e6f4f6", PAL["prov"][1], 1.8)
    s.text(rx + rw / 2, ry + 32, "18-PROVIDER-ROUTER", 15.5, bold=True)
    s.text(rx + rw / 2, ry + 58, "picks the brain,", 14.5, fill="#45586a")
    s.text(rx + rw / 2, ry + 77, "watches its limits,", 14.5, fill="#45586a")
    s.text(rx + rw / 2, ry + 96, "switches with no seam", 14.5, fill="#45586a")
    s.text(rx + rw / 2, ry + 126, "reads the catalog,", 13.5, fill="#45586a")
    s.text(rx + rw / 2, ry + 143, "never from memory", 13.5, fill="#45586a")
    s.arrow(door_x + door_w, door_y + door_h / 2, rx, ry + rh / 2)
    # conversation
    cx, cy, cw, ch = 784, 158, 164, 148
    s.rect(cx, cy, cw, ch, "#f2f5f9", BORDER, 1.8)
    s.text(cx + cw / 2, cy + 32, "THE CONVERSATION", 14.5, bold=True)
    s.text(cx + cw / 2, cy + 60, "chat home", 14.5, fill="#45586a")
    s.text(cx + cw / 2, cy + 88, "the model chip names", 13.5, fill="#45586a")
    s.text(cx + cw / 2, cy + 106, "the brain answering", 13.5, fill="#45586a")
    s.text(cx + cw / 2, cy + 132, "no seam in the flow", 13.5, fill="#45586a")
    s.arrow(rx + rw, ry + rh / 2, cx, cy + ch / 2)
    # failover ladder (below the provider column, which ends at y=434)
    ly = 452
    s.text(14, ly, "WHEN A FREE MODEL HITS ITS LIMIT, THE LADDER RUNS:", 15,
           bold=True, fill="#37485a", anchor="start", spacing="0.5")
    rungs = [
        ("1", "Free model answers"),
        ("2", "Next free model that fits the window"),
        ("3", "An API provider"),
        ("4", "The local model on the phone"),
        ("5", "Plain-words note: the shelf is dry"),
    ]
    rw2, rgap, ry2, rh2 = 176, 13, ly + 14, 62
    for i, (num, label) in enumerate(rungs):
        x = 14 + i * (rw2 + rgap)
        s.rect(x, ry2, rw2, rh2, "#fdf3e0" if i < 4 else "#f1f1ea",
               "#a87b2a" if i < 4 else "#77775f", 1.5)
        words, lines, cur = label.split(), [], ""
        for wd in words:
            if len(cur) + len(wd) + 1 <= 21:
                cur = (cur + " " + wd).strip()
            else:
                lines.append(cur); cur = wd
        lines.append(cur)
        s.text(x + rw2 / 2, ry2 + 20, f"STEP {num}", 12, bold=True, fill=MUTED, spacing="1")
        for li, ln in enumerate(lines[:2]):
            s.text(x + rw2 / 2, ry2 + 38 + li * 15, ln, 13, fill=INK)
        if i < 4:
            s.arrow(x + rw2 + 1, ry2 + rh2 / 2, x + rw2 + rgap - 1, ry2 + rh2 / 2, sw=1.6)
    ny = ry2 + rh2 + 30
    s.text(480, ny, "A partial reply is never retried and never resent; switches happen at a turn boundary.",
           15, fill="#37485a")
    s.text(480, ny + 22, "Every switch is written to shared/diagnostics with its reason: silent in chat, never silent in the log.",
           15, bold=True, fill="#37485a")
    return s


# ---------------------------------------------------------------- diagram 4
def context_chart():
    import math
    s = SVG(960, 452)
    s.text(480, 28, "STANDING CONTEXT LOAD, BEFORE THE FIRST WORD", 21, bold=True)
    s.text(480, 52, "Tokens, log scale. The rent a harness pays on every request.", 15, fill=MUTED)
    X0, X1 = 268, 928  # plot area for values 100 .. 100,000
    def vx(v):
        return X0 + (math.log10(v) - 2) / 3 * (X1 - X0)
    # window band
    band_x0, band_x1 = vx(2048), vx(4096)
    top, bot = 84, 330
    s.rect(band_x0, top, band_x1 - band_x0, bot - top, "#fdf3e0", "none", 0, 0)
    s.line(band_x0, top, band_x0, bot, "#a87b2a", 1.6, "5 4")
    s.line(band_x1, top, band_x1, bot, "#a87b2a", 1.6, "5 4")
    s.text((band_x0 + band_x1) / 2, top - 10, "OUR WHOLE LOCAL WINDOW", 13.5, bold=True, fill="#a87b2a")
    s.text((band_x0 + band_x1) / 2, bot + 40, "2,048 to 4,096", 13.5, bold=True, fill="#a87b2a")
    rows = [
        ("AndroidHarness, Code mode", 23100, AH_FILL, AH_BORDER),
        ("AndroidHarness, Chat mode", 14300, AH_FILL, AH_BORDER),
        ("Ours, agent mode", 1825, OUR_FILL, OUR_BORDER),
        ("Ours, chat mode", 625, OUR_FILL, OUR_BORDER),
    ]
    bh, y = 46, 96
    for i, (label, v, fill, border) in enumerate(rows):
        yy = y + i * (bh + 18)
        s.text(X0 - 14, yy + bh / 2 + 5.5, label, 16, anchor="end")
        s.rect(X0, yy, vx(v) - X0, bh, fill, border, 1.5, 5)
        s.text(vx(v) + 12, yy + bh / 2 + 5.5, f"{v:,}", 16, bold=True, anchor="start")
    # axis
    ay = bot + 14
    s.line(X0, ay, X1, ay, MUTED, 1.4)
    for v, lab in ((100, "100"), (1000, "1,000"), (10000, "10,000"), (100000, "100,000")):
        s.line(vx(v), ay, vx(v), ay + 7, MUTED, 1.4)
        s.text(vx(v), ay + 26, lab, 13.5, fill=MUTED)
    s.text(X0, ay + 26, "", 1)
    s.text(480, 428, "AndroidHarness spends six to eleven times our entire window before its user types a word.",
           15, fill="#37485a")
    return s


# ---------------------------------------------------------------- diagram 5
def approvals_ladder():
    s = SVG(960, 520)
    s.text(480, 28, "THE APPROVALS LADDER", 22, bold=True)
    s.text(480, 53, "The standing mode for tool actions. Higher rungs ask less; the floor never moves.",
           15, fill=MUTED)
    rungs = [
        ("RUNG 1", "Confirm everything", ["Ask before every tool action,", "reads included."], False),
        ("RUNG 2", "Confirm risky actions", ["Read freely; ask before", "edits and commands."], False),
        ("RUNG 3", "Full auto", ["Runs on its own, inside", "workspace and command", "safeguards."], False),
        ("RUNG 4", "Full access", ["No approvals. Shown in", "warning color everywhere."], True),
    ]
    base_y, step_w = 400, 222
    tops = [290, 220, 150, 80]
    x0, gap = 14, 14
    for i, (tag, name, desc, gated) in enumerate(rungs):
        x = x0 + i * (step_w + gap)
        top = tops[i]
        fill = WARN_FILL if gated else "#f2f5f9"
        border = WARN_BORDER if gated else BORDER
        s.rect(x, top, step_w, base_y - top, fill, border, 1.8)
        s.text(x + step_w / 2, top + 24, tag, 13, bold=True, fill=MUTED, spacing="1.5")
        s.text(x + step_w / 2, top + 50, name, 17.5, bold=True,
               fill=WARN_BORDER if gated else INK)
        for li, ln in enumerate(desc):
            s.text(x + step_w / 2, top + 76 + li * 18, ln, 14, fill="#45586a")
        if gated:
            s.rect(x + step_w / 2 - 99, top + 108, 198, 24, "#ffffff", WARN_BORDER, 1.4, 12)
            s.text(x + step_w / 2, top + 124.5, "GATED: DEVICE CREDENTIAL", 11.5, bold=True,
                   fill=WARN_BORDER)
    s.text(x0 + 4, tops[0] - 12, "asks most", 14, fill=MUTED, anchor="start")
    s.text(x0 + 4 * step_w + 3 * gap - 4, tops[3] - 12, "asks least", 14, fill=MUTED, anchor="end")
    # foundation slab: the BLOCKED floor
    fy = base_y + 14
    s.rect(14, fy, 932, 56, "#37485a", "#37485a", 0, 6)
    s.text(480, fy + 24, "THE BLOCKED FLOOR OUTRANKS EVERY RUNG", 16, bold=True, fill="#ffffff", spacing="0.5")
    s.text(480, fy + 45, "Banking, authenticator, and crypto apps are refused at every rung, Full access included.",
           14.5, fill="#e5ebf0")
    s.text(480, fy + 82, "The location ask, tool-derived memory confirms, and playbook installs also ask at every rung.",
           14.5, fill="#37485a")
    return s


BUILDERS = [
    ("system-grid.svg", grid_map),
    ("phase-roadmap.svg", roadmap),
    ("provider-router.svg", provider_router),
    ("context-budget.svg", context_chart),
    ("approvals-ladder.svg", approvals_ladder),
]

if __name__ == "__main__":
    outdir = sys.argv[1] if len(sys.argv) > 1 else os.path.dirname(os.path.abspath(__file__))
    os.makedirs(outdir, exist_ok=True)
    for name, fn in BUILDERS:
        svg = fn()
        svg.render(os.path.join(outdir, name))
        print("wrote", name)
