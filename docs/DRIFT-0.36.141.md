# DRIFT 0.36.141: the site box tells the truth about a cut-off page

David's report, 2026-12-31 21:48 to 21:49 EST, on
0.36.139, with screenshots: the stored
training-set-builder conversation shows a Site box
whose preview face is a white rectangle, and tapping
it opens his browser at the content:// page, also
white. His words: "It's not showing up." Bounded
hotfix under the campaign stop; 0.36.140 (Linux
environment part A) was already in flight off the
same base, so this fix sits at 0.36.141 and the
environment series' parts B to E shift to 0.36.142
to 0.36.145 (the queue note and the study note carry
the matching corrections).

## The root cause, with the evidence that separates it

The page is the cause, and the box's silence about
it is the defect.

The actual stored reply was pulled from the
front-door trace store on ubuntu-server
(~/front-door-live/traces/2026-12-31/proxy.jsonl,
trace tr_1887a2d99d8c1945679b49027bef64b1,
2026-12-31T04:42:28Z, model AlphaSi, finish_reason
"length"). The reply ran out of room at the era's
1,024-token cap (the cap David later ordered raised
to 32,768 in 0.36.132/133) inside the page's head:
the fenced HTML is 949 characters of doctype, head,
title, and a style element that never closes, ending
mid-CSS at "ul { padding-left: 1.3em; }". There is
no body at all.

An HTML parser never leaves an unclosed raw-text
element like style: everything after the open tag is
the element's text, the head never closes, and the
body stays empty. Every correct renderer therefore
shows blank for this document: the box preview, the
in-app full view, and Chrome through the browser
door, all three reproduced white on the emulator
(captures 01, 03, 04). The hand-off is not the
break: the cache file the app wrote for this page
was pulled off the emulator and compared
byte-for-byte with the stored fence content; it is
identical, 949 bytes. The door, the provider, and
the cache write all carried the page faithfully.
What 0.36.139 got wrong was presenting that white
rectangle as if it were the page, with no signal
that the page never arrived.

## The reproduction battery

One seeded thread on a fresh emulator (harness141),
twelve messages: the control page, David's actual
reply, and model-style pages: a DOM built by inline
JavaScript, a page loading CDN scripts and
stylesheets, a page with relative resource
references, a large page (124,529 bytes), a page
using DOM storage and module scripts, a non-ASCII
page, and three SVG diagrams. Run before the fix on
the unmodified 0.36.139 build and after on the
0.36.141 proof build. Full table in
app-captures/captures-0.36.141/evidence.txt.

Before: control renders; JS-built renders; CDN
renders with its stylesheet; large renders;
non-ASCII renders in the preview and complete
through the browser door; diagrams all render.
Two classes separate from the control:

- The cut-off page: blank on all three surfaces
  (above).
- The storage page: it rendered, but its own catch
  reported "Storage failed: SecurityError: Failed
  to read the 'localStorage' property from
  'Window': Access is denied for this document."
  The preview loaded the page with a null base URL,
  an opaque origin, so DOM storage throws. A page
  whose script touches storage without a catch
  breaks at that script: a real second blank class,
  one unguarded page away. The module script on
  the same page ran fine.
- The relative-references page rendered its text
  unstyled, its sibling picture broken, its sibling
  script dead: with a null base, relative references
  resolve nowhere.

## The fix

All in the box family's own modules.

- ContentBoxes.hasRenderableBody (pure, 12 new
  checks, ContentBoxesTest at 36): follows the
  parser. A body tag means a body exists, even when
  a script fills it; content after a closed head is
  body content; with neither, only text the parser
  would move out of the head counts, and an
  unclosed title, style, or script swallows
  everything after it. David's page fails the
  check; every other battery page passes.
- SiteBoxView: a closed page with no renderable
  body shows a plain note on its preview face:
  "This page arrived cut off, so there is nothing
  to show. What came through is in the Code view."
  A tap on the note flips to the Code face. A diag
  line records the call. While a reply is still
  streaming the box behaves as before (the Code
  face grows); the judgment lands when the block
  closes.
- One artifact, three surfaces: the preview now
  loads the written cache file through the share
  provider (loadUrl on ShareFileProvider.uriFor),
  the same bytes the browser door hands over, and
  the in-app fallback loads the same file (new
  BoxFullView.showWebFile). A real origin under the
  app's own provider is what fixes the storage
  class: after the fix the battery's storage page
  reports "localStorage and sessionStorage both
  worked" (capture 16).
- The cache write's freshness check compared the
  file's byte length to the string's character
  count, which never matches when a page holds any
  non-ASCII character (so such a page rewrote on
  every open) and could in principle match another
  page's file. The file name now carries the UTF-8
  byte length (site-<hash>-<bytes>.html) and the
  check compares bytes to bytes. The battery's
  non-ASCII page was byte-identical through the
  door before and after; this fix is correctness,
  recorded as such, not the cause of the white
  rectangle.

Settings loosened, named with reasons (the
security shape otherwise holds; the preview stays
non-interactive under its cover, file access stays
off everywhere, JavaScript was already on for the
site box and stays off for the diagram box):

- setAllowContentAccess(true) on the site box
  preview and both BoxFullView web views: required
  to load content:// at all. The only authority
  loaded is the app's own ShareFileProvider, which
  serves just the app's files and cache roots,
  canonical-path checked, read-only.
- setDomStorageEnabled(true) on the same views:
  per-origin storage on the device, under that
  provider origin; nothing leaves the phone. This
  is the setting the storage class needed.

## The diagram box

The same battery's spirit run over the diagram box
(SVG through its wrapped-page WebView road): the
control diagram (two boxes and a line), a rich
diagram (gradient, circle, two text lines), and a
viewBox-only diagram all rendered before and after
(captures 12 and 23, plus the rich diagram in the
before walk). The diagram road was not part of the
break and is unchanged.

## Named remainder

Relative references from a fenced page still do
not resolve to sibling files: after this fix they
resolve against the page's cache folder, but a
fenced page's siblings are never delivered with
it, so there is nothing to resolve to (capture 19:
the text renders, the sibling stylesheet, picture,
and script stay missing, exactly as before). A
page that needs its siblings has to arrive as
files, and an .html file named in a reply lands in
the generic file box by 0.36.139's standing rule.
Giving a fenced page's siblings a home is a
feature, not part of this hotfix.

## Proof

Emulator proof in app-captures/captures-0.36.141/
(23 captures plus evidence.txt), read by the lane
before reporting: David's box on the note face,
flipped to Code and back; the storage page working;
the control page rendering in the preview and full
size in the in-app view; the non-ASCII page
complete in Chrome; the CDN and large pages
rendering; the relative page's unchanged state
recorded honestly. Gates: see the landing note.
