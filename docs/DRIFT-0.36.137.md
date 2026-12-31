# DRIFT 0.36.137: Pros and Crews in the app's own language

David's order, 2026-12-31 14:38 EST, in the same
message as the two-screens order: "The UI for crews
and pros look like AI slop." Bounded job under the
campaign stop. Visual and structure only: no Pro or
Crew storage, editor, pull-in logic, or action
changed what it does.

## What was wrong

The two surfaces were built in a shape nothing else
in the app uses:

- The Pros screen stacked three giant full-width
  buttons at the top (New Pro, Crews, Propose a new
  Pro), then oversized cards, each card carrying two
  more big buttons (Start, Menu).
- The Crews screen put one giant New Crew button
  over oversized cards carrying three big buttons
  each (Open, Edit, Delete).
- No marks, no rows, no overflow: every action was a
  billboard, so the screens read as pasted on beside
  the home screens' list language.

## The study

Three sources, read before building:

1. The app's own home screens (Assistant and Code),
   the design language David has approved: HomeRows'
   chat rows are the shape: a horizontal row on the
   COLOR_SURFACE ground at RADIUS_CARD corners, 16 dp
   side and 12 dp vertical padding, a bold body name
   line, small muted lines under it, and a compact
   40 dp overflow box (ic_dots_h) at the right. The
   row tap opens; the overflow and long-press carry
   the menu. The icon set is the one drawn set in
   res/drawable (ic_plus, ic_brain, ic_nodes,
   ic_chev_right, the avatar glyphs). UiTheme carries
   every color and size as a named constant.
2. The original AndroidHarness's agent screens
   (ui/chat/components/ChatAgentsSheet.kt), the
   standing 1-for-1 reference for the face: an agent
   is a row with a drawn avatar tile at the left
   (48 dp rounded tile, one glyph, keyed by the same
   avatar keys our Pals carry: spark, study, write,
   research, idea, travel), the name and a small
   description in a column, and a compact overflow at
   the right carrying Edit, Duplicate, Delete. Its
   header is a title with a count line, not buttons.
   Taken: the avatar tile and the overflow menu
   shape. Not taken: its full-width Start button
   under each agent (the row itself is the start
   here, as the brief set), and its snapshot note
   line (our screens carry the strictness note
   instead, which is real per-Pro information).
3. The current ProsModule and CrewsModule surfaces
   (the before captures in
   app-captures/captures-0.36.137/), dispositioned
   above: what read as pasted-on was the button
   stack and the per-card button pairs, not the
   content: name, description, brain, strictness,
   members were all already there.

## What shipped

- ListRows (new): the drawn half of the shared face.
  A header builder (the BackBar title row with a
  compact add box at its right end: a plus glyph in a
  rounded surface box, MENU_BTN square), a mark tile
  (LIST_MARK 44 dp, LIST_MARK_GLYPH 22, LIST_MARK_RADIUS
  14, on COLOR_TILE_BLOB, the home tiles' muted blue),
  the avatar key to icon table (the same mapping the
  home surface uses for starter cards and the hero
  mark), the row shell (the chat rows' surface,
  radius, and padding), the text column (name with an
  optional badge, description, meta line, note line),
  the overflow box, and a quiet door row (glyph,
  label, right chevron) for Propose a new Pro. The
  three new sizes are named constants in UiTheme.
- ListRowText (new): the pure words half, pinned by
  ListRowsTest (22 checks). The tool set label never
  shows raw family ids ("No tools", "All tools",
  "N tool families"); the meta line joins brain,
  tools, and the short strictness with middle dots;
  the strictness note keeps the old card line's two
  in-force-difference wordings whole; the crew member
  line keeps table order.
- ProsModule: header with add (inert at the library
  cap, the old New Pro button's disabled state in
  header form; the header rebuilds with the list so
  the state stays true), the intro cut to two lines,
  Propose a new Pro as a door row under the header,
  the count folded into the Your Pros section label,
  and one row per Pro. Row tap starts that Pro's
  chat (the old Start button). The overflow carries
  Make active (the old card tap's switch, with its
  confirmation unchanged), Edit, Duplicate, Delete
  (built-ins: Duplicate only, as before). Long-press
  opens the same menu, the home rows' habit.
- CrewsModule: header with add, the intro cut to two
  lines, and one row per crew: the ic_nodes mark,
  the name, the member line, the count line. Row tap
  opens the crew (the old Open button). The overflow
  carries Edit and Delete, Delete behind its
  confirmation, unchanged. Empty state wording now
  points at the add box.
- The Pros screen's old Crews button is gone: it was
  one of the three stacked billboards, and Crews is
  a bottom bar destination of its own. CrewsActivity
  and its open() door stay for other callers.

## What did not change

Storage, the editor (PalEditActivity, CrewEditActivity,
ProCreationActivity), pull-in logic, start-chat
stamping, the active switch, duplicate and delete
semantics, and every door's target are exactly as
0.36.136 left them. No Rust was touched.

## Proof

Gates on ubuntu-server from the branch tree (private
CARGO_TARGET_DIR on the RAID): cargo fmt clean,
clippy clean, cargo test --workspace 2,777 passed /
0 failed / 2 ignored, javac exit 0 with 615 classes
(613 plus ListRows and ListRowText), and every
standalone Java suite green, including the new
ListRowsTest (22 checks).

Emulator proof in app-captures/captures-0.36.137/
(harness136, the 0.36.136 proof device upgraded in
place, proof APK badged 0.36.137 / 128): the before
frames show the old button stacks on the shipping
build; the after frames show the header add box,
the Propose door row, and rows in the chat-row
shape. A tap on the Aide row opened its chat (the
created thread's palSnapshot names aide); a crew
created through the new header add (Test Crew:
Aide, Coder) renders as a row and its tap opened
CrewChatActivity; the Aide overflow shows Make
active and Duplicate. One detour, recorded in
evidence.txt: the device held no chosen model, so
the first row tap took the standing no-model road
into onboarding; the 0.8B model was downloaded
through onboarding and the tap driven again.

Read with my own eyes before landing: the after
frames match the home screens' language. Same
surface ground, same corner radius, same row
padding, same small muted meta lines, same overflow
dots, same badge. The one honest difference: a Pro
row's meta line is denser than a chat row's second
line (brain, tools, and strictness on one line), and
it ellipsizes at the row's edge on a narrow screen;
the strictness words are the first thing cut. The
information order was chosen so what is cut last
matters least, and the full strictness story still
lives in the note line when it differs from the
rung in force.
