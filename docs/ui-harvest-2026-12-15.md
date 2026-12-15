# UI Harvest, 2026-12-15: AnythingLLM Mobile and PocketPal vs Phone Agent

Source material: David walked AnythingLLM Mobile end to end on his phone and
posted 25+ screenshots (2026-12-15). PocketPal screens are its own shipped
screenshot set from the cloned source (assets screenshots, Android folder).
Every claim below traces to a screenshot or the PocketPal source tree.

## The two reference apps, in one line each

- AnythingLLM Mobile: polished consumer front door. Dark theme, one decision
  per screen, no technical words. Hides the machine.
- PocketPal: power user workshop. Light Material theme, file names, sizes,
  speeds shown everywhere. Shows the machine.

## Screen by screen

### First run / onboarding
- AnythingLLM: welcome screen, one Get Started button, 3-step progress bars.
  Step 1 pick a model tier. Step 2 "what will you use it for" (decoration).
  Step 3 a privacy promise screen: chats, documents, agents on device,
  internet only when a job needs it.
- PocketPal: has OnboardingScreens in source; its public face is the model
  list itself, no promise screen.
- Phone Agent today: model chooser only.
- TAKE: a plain-words privacy line on our first run. True for us, costs
  nothing. SKIP the use-case question.

### Model choice
- AnythingLLM: three fixed tiers for every phone (Lightweight 811.84 MB =
  Qwen3.5 0.8B Q8_0, Balanced 2.16 GB, Powerful 3.79 GB = a 9B class model).
  Size stated in a confirm dialog before download. Progress on the card.
  Skip link at the bottom opens the external provider road instead.
- PocketPal: model cards with file names, sizes, parameter counts, Delete /
  Reset / Load, and red "Storage low!" warnings that grey out cards that do
  not fit the free space.
- Phone Agent today: three tiers sized to the actual phone (0.53 / 1.28 /
  2.71 GB), fit checked against total RAM, Recommended computed per device,
  too-big models disabled. This is ahead of both.
- KEEP OURS. TAKE PocketPal's storage check as a second fit gate (RAM fit
  plus free-space fit).

### Model library (past the front door)
- AnythingLLM: tapping the model chip opens the full shelf: Qwen3 and
  Qwen3.5 family (up to 4B Q6_K), Qwen3-VL vision, Gemma 3 and Gemma 4,
  IBM Granite, Liquid LFM2.5, Llama 3.2, quants printed in each blurb, plus
  "Add a model from Hugging Face": paste a repo id or URL, pick any GGUF
  quant in it.
- PocketPal: add-your-own model flow as well (the + button on Models).
- Phone Agent today: fixed catalog of three.
- TAKE: the paste-a-Hugging-Face-repo card. Our downloader already fetches
  from Hugging Face; this is mostly a screen and a file listing.

### External providers (the skip door)
- AnythingLLM: provider sheet in two groups. Local: LM Studio, Local AI,
  Lemonade, llmman, LiteLLM, Ollama. Cloud: ChatGPT (flagged EXPERIMENTAL),
  OpenAI, Anthropic, Gemini, OpenRouter, AWS Bedrock, DeepSeek, Fireworks,
  MiniMax, Moonshot, Novita, Together, xAI, Generic OpenAI. Picking one
  shows a form: base URL, model selection, Continue.
- Phone Agent today: none.
- TAKE, reshaped for David: "Use my server" pointing at his own llama-server
  (OpenAI-compatible endpoint) on the tailnet, phone brain when away. The
  long cloud list is not our product.

### Chat home
- AnythingLLM: top bar with drawer, logo, new thread, overflow. Model chip
  always visible under the title. Rotating greetings (seen: "Ready when you
  are.", "What are we working on?", "What's on your mind?", "Where should
  we start?") with three suggestion rows, each row carrying a small icon for
  the tool it implies (document, mail, globe, calendar). Overflow menu:
  Memories, Export Chat Thread.
- PocketPal: model name as the title, hamburger drawer with chat history
  grouped by date (rename / export / delete per chat), replies as plain
  full-width text with a speed footer under each ("0.89 tokens per second")
  and a copy button.
- Phone Agent today: plain transcript, status line, input row.
- TAKE: model chip, rotating greeting with suggestion rows, and PocketPal's
  per-reply speed footer (proof of performance, in the chat, free to add:
  we already time generation for the pulse diag).

### Composer and voice
- AnythingLLM: rounded dark composer, expand-to-fullscreen button, plus
  button (bottom sheet: Files / Reset / Tools / Settings as four round
  buttons), sliders button, mic button. Voice listening state: green mic
  pill, animated audio bars on the mic button.
- Phone Agent today: text field, Send, status text with animated Thinking
  dots (0.5.0).
- TAKE later: the four-button plus sheet shape when we have files, tools,
  and settings worth putting in it. SKIP fullscreen composer.

### Files and vision
- AnythingLLM: Files sheet offers Attach files / Gallery / Take photo.
  Vision is a separate 204.99 MB add-on download, offered at the moment of
  first photo attach, size stated before the tap.
- Phone Agent today: no attachments.
- TAKE the pattern (capability add-on, size stated, offered in context)
  when vision lands. Not now.

### Workspaces and settings
- AnythingLLM: workspaces are named buckets with own threads. Workspace
  settings expose name, system prompt (editable), temperature, context
  length (2048), max tool calls, vector count, delete. Every setting has a
  plain-words explanation under it.
- Phone Agent today: values live in AppConfig (named, dashboard-ready) but
  no user-facing settings screen.
- TAKE: a settings screen that surfaces AppConfig values with plain-words
  explanations. Same law as David's other builds: nothing hard coded,
  every value named and readable.

### Tools (the agent layer)
- AnythingLLM Tools sheet, each a named toggle with a one-line plain
  description. Default ON (read-only): Web Search, Web Scraping, Get
  Location (approximate), Get Time, Summarization. Default OFF (acts on the
  world): Create Scheduled Job, Create Files, and App Connections: Draft
  Email, Draft Text, Calendar. Alarms & Reminders and Open in Apps default
  ON but act through the phone's own apps after approval.
  The verbs matter: the assistant DRAFTS an email and opens it in the mail
  app; the human sends. Alarms set "after you approve them."
- PocketPal: same idea as Talents (calculate, datetime, render_html, opt-in
  web search) with an AgentRunner loop, aimed at developers.
- Phone Agent today: no tools.
- TAKE the whole pattern when tools land: named toggles, conservative
  defaults, draft-don't-send, approve-before-act. The cheap tools are
  Android intents (draft email, draft text, alarms, open-in-apps, time,
  location). The real work is the tool-call loop under the chat.

### Memories
- AnythingLLM: overflow menu opens Memories, "memories about you or your
  preferences," kept on device.
- Phone Agent today: none.
- TAKE: on-device memory list the owner can view and clear. For a personal
  phone agent this is core, not garnish.

### Reset
- AnythingLLM: Reset in the plus sheet clears the current thread, toast
  confirms "Chat history cleared," back to the empty state.
- Phone Agent today: no reset (restart the app).
- TAKE: trivial, fold into the chat home work.

## Build order candidates (David picks)

1. Chat home screen: model chip, rotating greeting + suggestions, reset,
   per-reply speed footer.
2. Model library: Hugging Face paste-your-own card, storage fit gate.
3. On-device memories.
4. Tools: toggle sheet + approval loop + the cheap intent tools.
5. Settings screen surfacing AppConfig.

Filed 2026-12-15 from David's screenshot walk. Not a build order until
David picks.
