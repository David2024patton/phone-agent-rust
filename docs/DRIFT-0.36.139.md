# DRIFT 0.36.139: the content box family for chat

David's orders, 2026-12-31 18:20, 18:23, and 18:24
EST: "I don't like raw code put in the chat. It needs
to get its own box that shows a little code but allows
you to scroll down and hit an arrow to see all the
code in the box as well as a way to see the code
working live." Then: for a site, the box shows the
site as a tiny image in the box, a toggle flips to
raw code with copy, and tapping the live preview
opens it bigger in the browser. Then: "Pics or
diagrams, PDFs, spreadsheets, etc everything should
have its own unique box with features etc." Bounded
job under the campaign stop.

## What was wrong

A fenced block in a reply rendered through one
CodeBlockView card, which was fine for code and wrong
for everything else: an HTML page arrived as a wall
of raw markup in a code card. Worse, a reply whose
fence never closed (a cut-off generation) fell back
to one plain text segment, so the whole reply,
markup and all, flooded the chat as raw text (the
run of 2026-12-31 morning). Streaming pieces were
plain text on the bubble the whole way, so code
showed raw while it arrived and only boxed up when
the reply finished. Attachments rode as small chips
with no preview and no doors. Nothing in a reply
could point at a file the run had produced.

## The split (ReplySegments, ContentBoxes)

ReplySegments stays the one pure splitter, and
grows: a FILE_REF kind for file references, and an
open flag on block segments. parse() is the finished
road; parseStreaming() is the live one. The one
deliberate behavior change: an unclosed fence now
yields a CODE_BLOCK segment carrying the content so
far (flagged open only on the streaming road),
replacing the whole-reply plain fallback. That
fallback was the raw-wall bug; a finished reply with
a genuinely unclosed fence now shows the box with
what the block holds, and the text before the fence
still renders as text.

File references: a markdown link whose target names
a known file kind, or a bare path or file-name token
naming one, becomes a FILE_REF candidate. Web links,
anchors, mailto, email addresses, and @mentions
never fire. A candidate is only a candidate:
ChatLog resolves it against the disk (absolute as
written, then the app's files folder, then the
workspace) and an unresolved reference renders as
the original text, unchanged. Nothing is faked.

ContentBoxes is the pure decision module beside it:
which box a fenced block gets (an html tag or
page-looking content makes a SITE, svg makes a
DIAGRAM, everything else CODE), which box a file
name gets, and the CSV/TSV preview parse (quote
aware, capped rows and columns). Both modules are
pinned by standalone suites: ReplySegmentsTest
(18 checks) and ContentBoxesTest (24 checks).

## The boxes, per kind

- CODE (CodeBlockView, grown from the old card):
  header with the language name, a copy button, and
  an expand arrow; the code sits in its own scroll
  area inside the box, 168 dp tall collapsed, up to
  480 dp expanded, the arrow flipping both ways.
  Long lines scroll sideways and never wrap (the
  pick, recorded here as the brief asked). While a
  block streams, the header carries a Writing note
  and the box fills in place.
- SITE (SiteBoxView): leads with the page itself, a
  small live rendered preview (WebView, 220 dp,
  non-interactive under a tap cover). A Preview/Code
  pill flips the face; the Code face is the code box
  with copy. Tapping the preview writes the page to
  cacheDir/content-box/ and opens it through
  FileDoors as text/html: the system browser takes
  it (proven in Chrome on the emulator). When no
  browser takes it, the fall back is BoxFullView's
  full-screen in-app preview. While the block
  streams, the box shows the Code face growing; the
  preview loads when the block closes or the user
  flips the toggle.
- DIAGRAM (DiagramBoxView): the same two-face shape
  for SVG, rendered scaled to width on the app
  ground; tap opens the full view with zoom
  controls. An SVG file a reply names gets this box
  too, read as text (256 KB cap) and checked to
  really be SVG first.
- PICTURE (PictureBoxView): name and kind line, a
  sampled thumbnail, tap for the full view
  (BoxFullView), Open and Share doors.
- PDF (PdfBoxView): name, page count and size from
  one PdfRenderer open, the first page rendered on
  white; tap anywhere opens it through the system
  viewer (proven: the Drive PDF viewer). A PDF that
  will not render keeps its box and doors and drops
  the count and preview, with a diag line.
- SHEET (SheetBoxView): name and size, and for CSV
  or TSV the first rows as a small table (6 rows,
  4 columns, first row bold) from the file's first
  64 KB; tap opens through the system.
- FILE (FileBoxView): the generic box: kind mark,
  name, plain-words kind and size, Open and Share.

Every file box shares one shell (FileBoxShell) and
one set of doors (FileDoors): Open hands the file to
the system through ShareFileProvider, Share sends it
the same way with a chooser. ShareFileProvider is a
hand-written provider (no androidx FileProvider in
this build) serving read-only descriptors only
under the app's files and cache roots, with a
canonical-path check on both the root and the
served file.

## The roads hooked

- Reply segments (MainActivity's chat): finished
  replies through renderReply, streaming pieces
  through the new renderStreaming, which converts
  the bubble into live parts once a fence or a
  reference appears and grows them in place;
  renderReply finalizes live parts from the
  finished text, so stored and just-finished
  threads render identically. Agent runs ride the
  same road through onLiveText.
- User attachments: the chip row under a user
  bubble is now a column of boxes by kind (image
  to the picture box, audio to the file box, the
  rest by extension). An item whose file is gone
  keeps the old naming chip: a box for a missing
  file would be a fake.
- Files a reply names: the FILE_REF road above.

## Dispositions and remainders

- Mermaid fences land in the CODE box. No mermaid
  renderer ships in the app; faking a render was
  not an option. A renderer release can re-point
  the one decision in ContentBoxes.
- Binary spreadsheets (xlsx and friends) land in
  the generic FILE box: no sheet parser ships, and
  the brief's table preview is scoped to readable
  sheets (CSV/TSV), which is what the box does.
- Crew chat (CrewChatActivity) keeps its own
  renderer in this release. The brief scopes this
  job to content inside replies on the main chat
  road and names the message containers, crew
  included, as 0.36.140's surface; the segment
  parts shape built here is what that work wraps.
- A live streamed reply was not capture-driven on
  the emulator (no model, no provider key there),
  so the Writing state has no capture in this set.
  The live path shares the exact parts machinery
  the restore captures prove, and its split
  decisions are unit pinned. Named remainder: drive
  one streamed reply on a device with a model and
  file the capture.
- Named values: the box sizes live as named
  constants in their box classes (PREVIEW_H_DP and
  friends), following the codebase's standing
  precedent for view geometry (CodeBlockView's own
  constants, UiTheme's list sizes in 0.36.137)
  rather than user-facing settings: they are layout
  facts of the boxes, not behavior a user tunes.
  The behavior switches this release needed were
  none: boxing is not optional, the way OCR is not.
- The seeded proof thread's files were written
  straight into the app's folders on the emulator;
  the thread itself rendered through the normal
  stored-thread restore road.

## Proof

Server gates: cargo test --workspace 2,786 passed /
0 failed / 2 ignored, clippy exit 0, fmt exit 0,
javac 635 classes, 12 standalone Java suites green
including the two new ones. Emulator proof in
app-captures/captures-0.36.139/ with evidence.txt:
every shipped box rendered from real content, the
code box collapsed and expanded, the site box on
both faces, the preview tap opening the page in
Chrome, the PDF opening in the system viewer, the
diagram and picture full views, the sheet table.
