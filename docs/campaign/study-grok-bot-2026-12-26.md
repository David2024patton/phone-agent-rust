# Study: Grok Bot docs, mined for Alpha83

Source: David's link set, 2026-12-26. Pages read in full: how-grok-bot-works,
bots (create and manage), chat-and-collaboration, files-and-results, pages,
use-cases (all docs.grok.com/grok-bot/*, updated 2026-11-23 to 2026-12-15).
Filed as combinable raw material per David's research-sharing stance: steal
shapes, do not copy the product.

## What Grok Bot is, in one paragraph

xAI's agent product: durable Bots, each with a name, picture, one job, its own
conversation and memory, all sharing one cloud computer (browser, command line,
persistent files, shared sign-ins, shared Vault). A primary Bot is the main
point of contact, checks in on its own, and coordinates the other Bots. Bots
draft outward actions for approval under Auto Review plus plain-word custom
rules. Work can be saved as a skill, then run as a routine on a schedule or a
trigger. Bots can also produce Pages (living reports and dashboards kept in a
per-Bot Library) and hand coding work to Grok Build cloud agents.

## Concept map: Grok Bot to Alpha83

- Bot (name, job, own memory and conversation) = Pro. Near one for one with
  David's identity (name, avatar, description) plus soul (persona,
  instructions). Their Bots are configured by telling them in chat; personal
  Bots no longer have a settings page. Ours has the structured editor. Both
  shapes exist in the wild; ours is more inspectable, theirs is lower friction.
- Primary Bot = the Assistant mode's face (Phase 21). It checks in on its own
  and routes work to specialist Bots. Matches the Phase 21 shape: morning
  brief, standing jobs, drafts, one face.
- Group chat (2 to 6 Bots, @mentions, one owner per stage, user directing) =
  Crews (Phase 22). Theirs is user-driven turn by turn; David's crews are full
  mesh Pro to Pro with David able to watch and interject, which goes further.
- Auto Review + Custom rules = the approvals ladder, with one shape worth
  stealing: rules are written in plain words against described actions ("send
  an email" -> Ask first / Allow automatically), and an approval card can offer
  "Always allow", which saves a matching rule. A plain-word rule layer over
  our rungs and tool classes would make the ladder legible to non-technical
  users. Their Ask first rule always stops a matching action, like our
  non-waivable asks.
- Only the user's own messages count as instructions (page content is data) =
  our standing doctrine already.
- Drafts: outgoing email and chat messages are prepared as editable draft
  cards, send or discard, with a per-Bot "Disable drafts" toggle. Phase 21's
  Drafts list should carry the per-Pro drafts on/off choice; theirs is per Bot
  and owner-only, not offered in group chats.
- Skills + routines: get a task working once, save the steps as a skill, then
  create a routine that runs it on a schedule OR when something happens (a
  Slack message, an email to the Bot). Phase 21 standing jobs are schedule
  based; the event-trigger half is worth adding to the spec.
- Memory: each Bot keeps preferences, user-given rules, and a dated work log.
  A few facts about the user (name, time zone) are shared by ALL Bots and
  propagate when any Bot learns them. Alpha83 has per-Pro memory and the master
  Pro list (roster only). Stealable: a thin shared "about the user" layer every
  Pro reads, kept separate from per-Pro memory. Their Bot decides on its own
  what to remember and the user corrects it in chat; there is no memory screen
  for personal Bots. Ours is the opposite and more auditable; keep ours.
- Duplicate: a copy carries profile, settings, skills, routines, avatar, but
  NOT conversation history, learned memory, or attachments. Our NG5 duplicate
  makes a full copy; check whether our copy carries memory, and if it does,
  Grok's exclusion is the safer default worth matching.
- Templates: a Bot can be shared as a template link carrying identity,
  description, skills, and routines, never memory, logins, or history; the
  recipient gets a copy. Public vs team-only links, plus a template gallery.
  Future Alpha83 candidate: Pro templates under the same split as David's
  open/private line (config shareable, memory and credentials never).
- dr eggbot: a marketplace Bot that interviews the user and sets up a roster
  of one-job Bots. Parallel to the Pro creation skill (Phase 22 addenda): ours
  researches the specialty first; theirs interviews first. The two compose:
  interview for scope, research for substance.
- tinkabot: a Bot that wraps any API in a plugin (MCP server plus skills),
  tests it, and publishes only when the user says so. Direct validation of the
  connector-growth direction: connectors as generated, tested plugins behind
  an approval, same shape as the capability router's registry idea.
- Pages: a Bot turns work into a living page (report, dashboard, tracker) that
  stays in its Library and stays current. A comment on one chart changes only
  that chart. Buttons on the page run routines or one action in a connected
  app. Live data reads as the viewer, with their own connections, after an
  Allow live data choice. Alpha83 has no equivalent surface. Candidate for a
  later phase: Pro-maintained pages, comment-scoped edits, live-data-as-viewer.
- Library: per Bot, everything it made (pages, files, media, links), grouped
  Today / This week / Older, pinnable, filterable by kind. Alpha83 has no
  per-Pro outputs library. Cheap, high-value surface if Pros start producing
  files: one Library per Pro over the workspace.
- Files and results discipline: ask for the artifact and its acceptance
  criteria up front; for consequential work, separate facts found, assumptions,
  actions completed, actions waiting for approval, unresolved questions. That
  five-part split is a good default shape for run summaries and the Work
  summary card.
- Voice: voice memos in the thread with expandable transcripts, plus live
  voice chat with one Bot (not in group chats). Phase 13 voice covers dictation
  and spoken replies; the voice memo card with transcript is a small surface
  worth copying when voice replies ship.
- Shared computer and takeover: all Bots share one cloud computer and its
  sign-ins; for SSO, passkey, or a CAPTCHA the Bot cannot solve, the user
  takes control of the screen, finishes the step, and hands it back. Alpha83's
  phone-first doctrine inverts the topology (phone is the seat, computers are
  arms) but the takeover pattern matches Phase 8's supervised hands.

## The big design difference, stated plainly

Grok Bots are NOT separated from each other: shared computer, shared files,
shared sign-ins, shared Vault, and their docs warn the user about exactly
that. Alpha83 chose the opposite: crew isolation, per-Pro scoped memory, the
BLOCKED floor, per-Pro skill reach. For a local, phone-first harness holding
the user's real credentials, isolation is the safer default and Grok's own
warnings read as evidence for David's call.

## Short steal list for the campaign backlog

1. Plain-word approval rules over the ladder, with an always-allow style save
   on the approval card (their Custom rules shape).
2. Event triggers for standing jobs, not only schedules (routines).
3. A thin shared about-the-user facts layer every Pro reads.
4. Duplicate excludes memory (check ours, match if it does not).
5. Per-Pro drafts on/off (Phase 21 Drafts).
6. Per-Pro Library of outputs (new small surface).
7. Five-part result split (facts, assumptions, done, waiting, unresolved) as
   the Work summary default.
8. Later-phase candidates: Pro templates (config only), Pro-maintained pages
   with comment-scoped edits.
