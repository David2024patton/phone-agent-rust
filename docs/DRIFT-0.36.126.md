# DRIFT 0.36.126: run check packs for eight more languages

## What this release is

0.36.125 gave the run checks nine packs. David's next
question (2026-12-29) named the languages still missing:
"What about HTML, PHP, C, java, c++, c#, sql, react, etc".
This release adds one pack per named language: html (9
rules), php (13), c (8), java (12), cpp (10), csharp (11),
sql (7), and react (6). The registry now carries seventeen
packs and 136 rules. Nothing else changes: the packs flow
through the settings and Checks screen that 0.36.125
built, each new pack defaults on and is individually
toggleable through checks_disabled_packs, and no plumbing
shape was added or altered.

Base: main at b19f030 (records commit on top of the
0.36.125 merge, 31c5123). Version 0.36.126, versionCode
117.

## Per-part disposition

- Packs (core/37-run-checks/packs/*.json, same shape and
  include_str! loading as 0.36.125): eight new files, 76
  new rules, all written for this build in the workbench
  rule style. Per-pack rule tables, sources, and the
  left-out list are in packs/PACKS.md.
- Modeled on the standard checkers (David's added source
  material, 2026-12-29): each pack is modeled on the
  checker Super-Linter curates for its language (HTMLHint,
  PHP CodeSniffer, cpplint, checkstyle, sqlfluff, dotnet
  format's .NET analyzers, ESLint with eslint-plugin-react
  and eslint-plugin-jsx-a11y), with the analysis-tools.dev
  catalog as the secondary source (flawfinder for the C
  family). Four rules came straight from those lists:
  checkstyle's FileTabCharacterCheck and LineLengthCheck
  (limit 120 here), and cpplint's whitespace/line_length
  and build/namespaces. Checks that need a real parser or
  dataflow (PHPStan, Psalm, cppcheck) stay on the
  left-out list in PACKS.md with their reasons. None of
  the tools runs on device; they are source material only.
- Grammar decision: the Critic Workbench engine (branch
  import/critic-workbench-2026-12-28) pins tree-sitter
  grammars for exactly the five languages 0.36.125 ported
  (go, javascript, python, rust, typescript). It pins no
  grammar for HTML, PHP, C, Java, C++, C#, or SQL, so no
  grammar was ported for the new packs: all eight are
  pattern based, and the html pack also uses the ported
  html_dom primitive for three rules (the same primitive
  the web pack's seed rules use). Native library growth
  from grammars: zero bytes. The only size growth is the
  pack JSON text, carried in the binary as bundled
  strings, 70,612 bytes across the eight files.
- React rides alongside, not instead: the javascript
  pack already scopes its rules to .jsx files and the
  typescript pack to .tsx files, so TODO, debug output,
  secret, eval, and empty catch shapes on React files are
  already covered there. The react pack carries only
  React idioms (dangerouslySetInnerHTML, javascript:
  hrefs in JSX, index keys, the componentWill family,
  ReactDOM.render), so no file is double-flagged for the
  same shape by two packs.
- The web pack's HTML seed rules stay where they are;
  no existing rule id is duplicated. The html pack is the
  document-level set (lang, iframe titles, cleartext
  URLs, inline script sinks) the seed set does not carry.
- The C++ pack does not claim the .h extension: it is
  shared with C, and the C pack scopes it, so a header is
  checked once. The C pack's string and scanf shapes
  apply to C++ headers unchanged.
- Registry (packs.rs): eight PackMeta entries in display
  order (react after typescript, then html, php, c, java,
  cpp, csharp, sql; web, ci, headers stay last) and the
  matching include_str! arms. Enablement semantics are
  unchanged: a pack runs when it is not in
  checks_disabled_packs.

## Honesty record

The left-out list lives in packs/PACKS.md and is part of
this release's record: AST and dataflow checks for the
new languages (no grammars exist to port), cross-element
HTML correlation (html_dom reads one element at a time),
a PHP rule for the absence of prepared statements (the
pattern guards test matched text only, never the whole
file), PHP echo XSS (escaped versus raw is not visible in
the text), C and C++ memory errors (need dataflow), Java
type-dependent checks, React hooks and effect dependency
analysis (need call order and dataflow), and SQL dynamic
execution (dialect shapes). The two SQL no-WHERE rules
use the must_not_match guard over the statement text up
to its semicolon; a statement with no terminating
semicolon is not matched, and that limit is recorded in
PACKS.md rather than hidden.

## What is deliberately not in this release

- No APK is built or published by this release's landing
  job; that is a separate job, as with 0.36.125.
- No settings, JNI, screen, or wiring changes: none were
  needed, and none were made.
- Phase 16's model pass and claims checks remain unbuilt,
  as recorded in 0.36.125.

## Proof

- pa-run-checks fixture tests: one per new pack, each
  driving check_files end to end: a dirty file tripping a
  named rule (document.write for html, an include of
  request input for php, strcpy for c, an empty catch for
  java and for cpp, BinaryFormatter for csharp, a DELETE
  with no WHERE for sql, dangerouslySetInnerHTML for
  react) and a clean file of the same language producing
  zero findings from that pack. The registry tests now
  pin all seventeen pack ids in order, assert every pack
  carries rules, and pin the enablement counts (17 packs,
  16 with headers disabled).
- Full workspace gates (cargo test --workspace, clippy,
  fmt, javac) run on ubuntu-server for the landing;
  results are recorded in
  docs/campaign/0.36.126-landing-state.md.
