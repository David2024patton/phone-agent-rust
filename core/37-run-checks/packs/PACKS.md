# Run check packs

One JSON file per pack in this folder. A pack file has the shape
`{ id, name, blurb, rules }`, where each rule is a workbench engine
Rule record (schema_version "1.0"). Packs are loaded with
`include_str!` by `packs.rs` and every pack is individually
toggleable in the app settings. All packs default on except
`headers`, which defaults off.

| Pack | File | Rules | Source |
| - | - | - | - |
| hygiene | hygiene.json | 12 | Converted seed rules |
| ci | ci.json | 4 | Converted seed rules |
| web | web.json | 5 | Converted seed rules |
| headers | headers.json | 4 | Converted seed rules |
| rust | rust.json | 6 | New in 0.36.125 |
| go | go.json | 6 | New in 0.36.125 |
| python | python.json | 8 | New in 0.36.125 |
| javascript | javascript.json | 7 | New in 0.36.125 |
| typescript | typescript.json | 8 | New in 0.36.125 |
| react | react.json | 6 | New in 0.36.126 |
| html | html.json | 9 | New in 0.36.126 |
| php | php.json | 13 | New in 0.36.126 |
| c | c.json | 8 | New in 0.36.126 |
| java | java.json | 12 | New in 0.36.126 |
| cpp | cpp.json | 10 | New in 0.36.126 |
| csharp | csharp.json | 11 | New in 0.36.126 |
| sql | sql.json | 7 | New in 0.36.126 |

Total: 136 rules. 25 converted seed rules, 111 new rules, and 1 seed
rule excluded (see below).

Grammar backing: the five 0.36.125 language packs (rust, go,
python, javascript, typescript) sit in a crate that also carries
the workbench tree-sitter grammars for those languages, so AST
primitives can evaluate against them. The workbench engine pins
no grammar for HTML, PHP, C, Java, C++, C#, or SQL, so all eight
0.36.126 packs are pattern-only (the html pack also uses the
html_dom primitive). No grammar crates were added for them, and
the native library grows by zero bytes from grammars.

## Seed conversion

The seed rules come from the Critic Workbench engine on branch
`import/critic-workbench-2026-12-28`, files
`critic-workbench/engine/src/seeds/pack_a.rs` (5 rules),
`pack_b.rs` (20 rules), and `walk.rs` (1 rule). Each converted
record keeps the seed's id, title, lens, severity, limits, and spec
exactly. The seed files also carry a `verification` block on each
record; that block is not part of the engine Rule record shape, so
it is not carried into the packs. Its provenance stays with the
seed sources and with `seeds.rs` in this crate.

Classification followed the pack definitions in the 0.36.125
landing note, with these calls worth recording:

* Every Pack A pattern and sequence_order rule went to `hygiene`,
  including ENG-CODE-JS-FRAGILE-TEXT-CHECK (JavaScript scoped, but
  a general code smell, and Pack A pattern rules were assigned to
  hygiene as a group) and ENG-SEC-FETCH-POST-NO-CSRF (a web
  behavior, but again a Pack A pattern rule).
* ENG-AI-PROMPT-INJECTION-PAYLOAD went to `hygiene` even though
  its file globs include HTML: its subject is material of any
  kind, not the web surface.
* ENG-DOM-CARD-FORM-3P-SCRIPT and ENG-SEC-WEBRTC-EXFIL-SURFACE
  are pattern rules, not html_dom rules, but both are scoped to
  web page files and web page subjects, so both went to `web`.
* ENG-PHP2SHELL-UNPATCHED-BASE went to `hygiene`: it is a pattern
  rule over ini and Dockerfile text, not a header check, so it
  does not follow ENG-PHP2SHELL-HEADER-VER into `headers`.
* ENG-INFRA-NFS-EXPOSED and ENG-INFRA-ROOT-CONTAINER went to
  `hygiene`: compose and Dockerfile configuration is general
  infrastructure, not one language or the web surface.

### Mapping table

| Rule id | Source pack | Destination pack |
| - | - | - |
| ENG-A11Y-IMG-EMPTY-ALT | A | web |
| ENG-CODE-JS-FRAGILE-TEXT-CHECK | A | hygiene |
| ENG-OPS-GO-HEALTH-AFTER-MIDDLEWARE | A | hygiene |
| ENG-SEC-FETCH-POST-NO-CSRF | A | hygiene |
| ENG-UX-NONSTANDARD-HASH-ROUTE | A | web |
| ENG-AI-LLMJACKING-EXPOSED-KEY | B | hygiene |
| ENG-AI-PROMPT-INJECTION-PAYLOAD | B | hygiene |
| ENG-CI-EXPR-INJECTION | B | ci |
| ENG-CI-UNPINNED-ACTION-SHA | B | ci |
| ENG-CI-UNSAFE-PR-TARGET | B | ci |
| ENG-CI-WRITE-ALL-PERMS | B | ci |
| ENG-DOM-CARD-FORM-3P-SCRIPT | B | web |
| ENG-DOM-INLINE-ONERROR-INJECT | B | web |
| ENG-GROWTH-AI-DISCOVERABILITY | B | headers |
| ENG-HDR-CHECKOUT-CONN-ALLOWLIST | B | headers |
| ENG-HDR-CONN-ALLOWLIST-INFO | B | headers |
| ENG-INFRA-NFS-EXPOSED | B | hygiene |
| ENG-INFRA-ROOT-CONTAINER | B | hygiene |
| ENG-PHP2SHELL-HEADER-VER | B | headers |
| ENG-PHP2SHELL-UNPATCHED-BASE | B | hygiene |
| ENG-SC-COMPROMISED-PKG-BLOCKLIST | B | hygiene |
| ENG-SC-FLOATING-DEPS | B | hygiene |
| ENG-SC-LIFECYCLE-EXEC | B | hygiene |
| ENG-SEC-WEBRTC-EXFIL-SURFACE | B | web |
| ENG-WASM-VULN-RUNTIME-PIN | B | hygiene |
| WALK-MOBILE-ONLY-SCRIPT | walk | excluded |

Count check: 25 seed rules placed (Pack A 5, Pack B 20), 1 walk
rule excluded, 26 total accounted for.

### Excluded rule

WALK-MOBILE-ONLY-SCRIPT (primitive `walker_diff`, from walk.rs)
is not shipped in any pack. It reads dual viewport walker
captures, a desktop and a mobile presentation of the same route,
and a phone run never produces those captures, so the rule could
only ever evaluate to nothing. It stays in `seeds.rs` with the
rest of the ported seed module for parity with the workbench.

## New per-language packs

The five language packs are new rules written for this release in
the workbench rule style, grounded in the workbench code
checklist themes (secrets never in code, errors handled
explicitly and never swallowed, injection surfaces, debugging
built in rather than left behind). They are not conversions of
checklist items. Every rule uses the `pattern` primitive, scopes
its file globs to the language's extensions, and excludes test
files where the language has a test file convention.

The pattern primitive runs one regex over a whole file's content
with the Rust regex crate: matches can span lines only when the
pattern itself reaches across them, and the `must_also_match` and
`must_not_match` guards test the matched text only, never the
whole file. Every new rule below is a single line shape or a
small window shape that this contract can express honestly.

### rust.json

| Rule id | Severity | Catches |
| - | - | - |
| ENG-RUST-UNFINISHED-MACRO | low | todo! or unimplemented! macro still in code |
| ENG-RUST-TODO-MARKER | low | TODO or FIXME marker |
| ENG-RUST-HARDCODED-SECRET | high | Credential named variable assigned a string literal |
| ENG-RUST-TLS-VERIFICATION-DISABLED | high | danger_accept_invalid_certs or danger_accept_invalid_hostnames set to true |
| ENG-RUST-SHELL-COMMAND-STRING | high | Command::new for a shell followed by a -c argument |
| ENG-RUST-RESULT-DISCARDED-OK | medium | Statement that ends in .ok(); and discards the value |

### go.json

| Rule id | Severity | Catches |
| - | - | - |
| ENG-GO-TODO-MARKER | low | TODO or FIXME marker |
| ENG-GO-HARDCODED-SECRET | high | Credential named variable or field assigned a string literal |
| ENG-GO-TLS-SKIP-VERIFY | high | InsecureSkipVerify set to true |
| ENG-GO-ERROR-DISCARDED | medium | Error assigned to the blank identifier (_ = err) |
| ENG-GO-SHELL-COMMAND-STRING | high | exec.Command starting a shell with a -c argument |
| ENG-GO-SQL-STRING-BUILD | high | SQL statement text built with fmt.Sprintf |

### python.json

| Rule id | Severity | Catches |
| - | - | - |
| ENG-PY-TODO-MARKER | low | TODO or FIXME marker |
| ENG-PY-DEBUGGER-LEFT | low | pdb.set_trace, breakpoint, or import pdb |
| ENG-PY-HARDCODED-SECRET | high | Credential named variable assigned a string literal |
| ENG-PY-TLS-VERIFY-DISABLED | high | Request call passing verify=False |
| ENG-PY-BARE-EXCEPT-PASS | medium | Bare or Exception only except block whose body is only pass |
| ENG-PY-OS-SYSTEM-CALL | high | os.system call |
| ENG-PY-SUBPROCESS-SHELL-TRUE | high | subprocess call with shell=True |
| ENG-PY-PICKLE-LOAD | high | pickle.load or pickle.loads on serialized data |

### javascript.json

| Rule id | Severity | Catches |
| - | - | - |
| ENG-JS-TODO-MARKER | low | TODO or FIXME marker |
| ENG-JS-DEBUG-OUTPUT-LEFT | low | console.log, console.debug, or a debugger statement |
| ENG-JS-HARDCODED-SECRET | high | Credential named variable or property assigned a string literal |
| ENG-JS-TLS-REJECT-UNAUTHORIZED-OFF | high | rejectUnauthorized set to false |
| ENG-JS-EMPTY-CATCH | medium | Catch block with an empty body |
| ENG-JS-EXEC-TEMPLATE-STRING | high | child_process exec called with a template string |
| ENG-JS-EVAL-CALL | high | eval call |

### typescript.json

| Rule id | Severity | Catches |
| - | - | - |
| ENG-TS-TODO-MARKER | low | TODO or FIXME marker |
| ENG-TS-DEBUG-OUTPUT-LEFT | low | console.log, console.debug, or a debugger statement |
| ENG-TS-HARDCODED-SECRET | high | Credential named variable or property assigned a string literal |
| ENG-TS-TLS-REJECT-UNAUTHORIZED-OFF | high | rejectUnauthorized set to false |
| ENG-TS-EMPTY-CATCH | medium | Catch block with an empty body |
| ENG-TS-EXEC-TEMPLATE-STRING | high | child_process exec called with a template string |
| ENG-TS-EVAL-CALL | high | eval call |
| ENG-TS-TYPE-CHECK-SUPPRESSED | low | @ts-ignore or @ts-nocheck comment |

## Second wave packs (0.36.126)

Eight packs added for the languages named after 0.36.125
shipped, written in the same workbench rule style and under
the same honesty bar: every rule is a single line shape or a
small window shape the pattern primitive can express, scoped
to the language's real file extensions, with test files
excluded where the language has a test file convention. The
html pack also uses the html_dom primitive, the same one the
web pack's seed rules use. The react pack carries only React
idioms: the javascript pack already scopes its rules to
.jsx files and the typescript pack to .tsx files, so TODO,
debug output, secret, eval, and empty catch shapes on React
files are covered there and are not duplicated here.

### react.json

| Rule id | Severity | Catches |
| - | - | - |
| ENG-REACT-DANGEROUSLY-SET-INNERHTML | high | dangerouslySetInnerHTML prop rendering a raw HTML string |
| ENG-REACT-JAVASCRIPT-URL | high | JSX href holding a javascript: URL |
| ENG-REACT-BLANK-TARGET-NO-NOOPENER | medium | JSX link with target _blank and no noopener in its rel |
| ENG-REACT-INDEX-AS-KEY | low | Array index (index, idx, or i) used as a list key |
| ENG-REACT-UNSAFE-LIFECYCLE | low | componentWillMount, componentWillReceiveProps, or componentWillUpdate |
| ENG-REACT-LEGACY-ROOT-RENDER | low | ReactDOM.render, the legacy root API |

### html.json

| Rule id | Severity | Catches |
| - | - | - |
| ENG-HTML-TODO-MARKER | low | TODO or FIXME marker |
| ENG-HTML-MISSING-LANG | medium | html element with no lang attribute (html_dom) |
| ENG-HTML-IFRAME-NO-TITLE | medium | iframe with a src and no title attribute (html_dom) |
| ENG-HTML-JAVASCRIPT-URL | high | Anchor href holding a javascript: URL (html_dom) |
| ENG-HTML-BLANK-TARGET-NO-NOOPENER | medium | Link with target _blank and no noopener in its rel |
| ENG-HTML-MIXED-CONTENT | medium | src or href attribute pointing at an http:// URL |
| ENG-HTML-FORM-CLEARTEXT-ACTION | high | Form action pointing at an http:// URL |
| ENG-HTML-DOCUMENT-WRITE | medium | document.write or document.writeln call in an inline script |
| ENG-HTML-INNERHTML-SINK | high | Assignment to innerHTML in an inline script |

The web pack's seed rules stay where they are and are not
duplicated: image alt hygiene, the img onerror rule, the
card form third-party script rule, and the fragment route
rule all keep their ENG-A11Y, ENG-DOM, ENG-SEC, and ENG-UX
ids in web.json. The html pack's javascript: URL rule is the
anchor-element form of a shape the seed set does not carry.

### php.json

| Rule id | Severity | Catches |
| - | - | - |
| ENG-PHP-TODO-MARKER | low | TODO or FIXME marker |
| ENG-PHP-HARDCODED-SECRET | high | Credential named variable or array key assigned a string literal |
| ENG-PHP-EVAL-CALL | high | eval call |
| ENG-PHP-INCLUDE-USER-INPUT | high | include or require path taken straight from a superglobal |
| ENG-PHP-SQL-STRING-INTERPOLATION | high | SQL verb and a variable inside one double-quoted string |
| ENG-PHP-SQL-STRING-CONCAT | high | SQL statement string joined by concatenation |
| ENG-PHP-MYSQL-QUERY | high | mysql_query, from the extension removed in PHP 7 |
| ENG-PHP-SHELL-EXEC-USER-INPUT | high | exec family call carrying a superglobal in its command argument |
| ENG-PHP-UNSAFE-UNSERIALIZE | high | unserialize called on a superglobal |
| ENG-PHP-EXTRACT-USER-INPUT | high | extract called on a superglobal |
| ENG-PHP-ERROR-REPORTING-OFF | medium | error_reporting(0) |
| ENG-PHP-DEBUG-OUTPUT | low | var_dump or print_r call |
| ENG-PHP-WEAK-PASSWORD-HASH | medium | md5 or sha1 over a password-named variable |

### c.json

| Rule id | Severity | Catches |
| - | - | - |
| ENG-C-TODO-MARKER | low | TODO or FIXME marker |
| ENG-C-HARDCODED-SECRET | high | Credential named variable assigned a string literal |
| ENG-C-UNSAFE-STRING-FUNCTION | high | gets, strcpy, strcat, sprintf, or vsprintf call |
| ENG-C-SCANF-UNBOUNDED-WIDTH | high | scanf family call with %s and no field width |
| ENG-C-SYSTEM-CALL | medium | system call |
| ENG-C-FORMAT-STRING-VARIABLE | high | printf called with a bare variable as the format argument |
| ENG-C-UNSAFE-TEMP-NAME | medium | tmpnam or mktemp call |
| ENG-C-LONG-LINE | low | Line past 80 characters (cpplint whitespace/line_length) |

### java.json

| Rule id | Severity | Catches |
| - | - | - |
| ENG-JAVA-TODO-MARKER | low | TODO or FIXME marker |
| ENG-JAVA-HARDCODED-SECRET | high | Credential named variable or field assigned a string literal |
| ENG-JAVA-EMPTY-CATCH | medium | Catch block with an empty body |
| ENG-JAVA-DEBUG-OUTPUT | low | System.out or System.err print call |
| ENG-JAVA-PRINT-STACK-TRACE | low | printStackTrace used as the error handling |
| ENG-JAVA-RUNTIME-EXEC-STRING | high | Runtime.exec called with a single command string |
| ENG-JAVA-SQL-STRING-BUILD | high | execute family call receiving a concatenated statement |
| ENG-JAVA-TRUST-ALL-CERTS | high | checkClientTrusted or checkServerTrusted with an empty body |
| ENG-JAVA-WEAK-CRYPTO | medium | MD5 or SHA-1 digest, or the DES cipher, requested by name |
| ENG-JAVA-UNSAFE-DESERIALIZE | medium | readObject deserialization entry point |
| ENG-JAVA-TAB-CHARACTER | low | Tab character in the source (checkstyle FileTabCharacterCheck) |
| ENG-JAVA-LONG-LINE | low | Line past 120 characters (checkstyle LineLengthCheck, limit set at 120 here) |

### cpp.json

The C++ pack mirrors the C pack's shapes under ENG-CPP ids
and adds the empty catch rule. Its globs claim the C++
extensions (.cpp, .cc, .cxx, .hpp, .hh, .hxx, .inl) and
deliberately not .h: that extension is shared with C and
the C pack scopes it, so a header is checked once, by the
C pack, whose string and scanf shapes apply to C++ headers
unchanged.

| Rule id | Severity | Catches |
| - | - | - |
| ENG-CPP-TODO-MARKER | low | TODO or FIXME marker |
| ENG-CPP-HARDCODED-SECRET | high | Credential named variable assigned a string literal |
| ENG-CPP-UNSAFE-STRING-FUNCTION | high | gets, strcpy, strcat, sprintf, or vsprintf call |
| ENG-CPP-SCANF-UNBOUNDED-WIDTH | high | scanf family call with %s and no field width |
| ENG-CPP-SYSTEM-CALL | medium | system call |
| ENG-CPP-FORMAT-STRING-VARIABLE | high | printf called with a bare variable as the format argument |
| ENG-CPP-UNSAFE-TEMP-NAME | medium | tmpnam or mktemp call |
| ENG-CPP-EMPTY-CATCH | medium | Catch block with an empty body |
| ENG-CPP-LONG-LINE | low | Line past 80 characters (cpplint whitespace/line_length) |
| ENG-CPP-USING-NAMESPACE-HEADER | low | Using directive in a header (cpplint build/namespaces) |

### csharp.json

| Rule id | Severity | Catches |
| - | - | - |
| ENG-CS-TODO-MARKER | low | TODO or FIXME marker |
| ENG-CS-HARDCODED-SECRET | high | Credential named variable or property assigned a string literal |
| ENG-CS-EMPTY-CATCH | medium | Catch block (including the bare catch form) with an empty body |
| ENG-CS-SQL-STRING-BUILD | high | SqlCommand, CommandText, or FromSqlRaw built by concatenation or interpolation |
| ENG-CS-TLS-VALIDATION-DISABLED | high | DangerousAcceptAnyServerCertificateValidator, or a validation callback answering true unconditionally |
| ENG-CS-PROCESS-SHELL-START | medium | Process.Start launching cmd, powershell, bash, or sh by name |
| ENG-CS-DEBUG-OUTPUT | low | Console.WriteLine call |
| ENG-CS-WEAK-CRYPTO | medium | MD5 or SHA1 provider, or the DES provider, used |
| ENG-CS-UNSAFE-BINARY-FORMATTER | high | BinaryFormatter type used |
| ENG-CS-NONCRYPTO-RANDOM | low | System.Random constructed |
| ENG-CS-ASYNC-VOID | low | async void method |

### sql.json

| Rule id | Severity | Catches |
| - | - | - |
| ENG-SQL-TODO-MARKER | low | TODO or FIXME marker |
| ENG-SQL-SELECT-STAR | low | SELECT * |
| ENG-SQL-DELETE-NO-WHERE | high | DELETE statement whose text up to the semicolon holds no WHERE |
| ENG-SQL-UPDATE-NO-WHERE | high | UPDATE statement whose text up to the semicolon holds no WHERE |
| ENG-SQL-DESTRUCTIVE-STATEMENT | medium | DROP TABLE, DROP DATABASE, DROP SCHEMA, or TRUNCATE TABLE |
| ENG-SQL-GRANT-ALL-ON-ALL | high | GRANT ALL on *.* |
| ENG-SQL-LITERAL-PASSWORD | high | IDENTIFIED BY or PASSWORD = with a literal password |

The two no-WHERE rules use the pattern primitive's
must_not_match guard the way the spec intends: the pattern
takes the whole statement up to its semicolon, and the
guard tests that matched text for a WHERE. A statement
with no terminating semicolon is not matched; that limit
is recorded here rather than papered over.

## Modeled on the standard checkers (0.36.126)

Each second wave pack is modeled on the standard checker for
its language, the picks the Super-Linter project curates per
language, with the analysis-tools.dev static analysis catalog
as the secondary source. The tools are source material only;
none of them runs on device. Only the checks a pattern or
html_dom rule can honestly state were converted; the rest
stay on the left-out list below.

| Pack | Modeled on | What carried over |
| --- | --- | --- |
| html | HTMLHint | ENG-HTML-MISSING-LANG is HTMLHint's html-lang-require. The iframe title rule follows jsx-a11y practice; image alt itself is the web pack seed rule (the shape of HTMLHint's alt-require). The remaining rules are the document security shapes (cleartext form actions, javascript: URLs, document.write) that sit beside HTMLHint's list. |
| php | PHP CodeSniffer (sniffs); PHPStan and Psalm named but not converted | The pack follows the sniff tradition: discouraged and dangerous function shapes stated as text patterns. PHPStan and Psalm are type and taint analyzers over a real parser; nothing of theirs is honestly a pattern, so they are left out below, not imitated. |
| c | flawfinder, cpplint | The unsafe function set (strcpy, strcat, sprintf, gets, tmpnam, system) is flawfinder's published hit list. ENG-C-LONG-LINE is cpplint's whitespace/line_length at its default 80. |
| java | checkstyle | ENG-JAVA-TAB-CHARACTER is FileTabCharacterCheck, ENG-JAVA-LONG-LINE is LineLengthCheck with the limit set at 120 instead of checkstyle's default 80, and ENG-JAVA-TODO-MARKER is TodoCommentCheck. The security shapes follow the same themes checkstyle configurations commonly add as regexp checks. |
| cpp | cpplint, flawfinder; cppcheck named but not converted | ENG-CPP-LONG-LINE is whitespace/line_length (default 80) and ENG-CPP-USING-NAMESPACE-HEADER is build/namespaces. The function set is flawfinder's, as in the C pack. cppcheck's findings need dataflow and stay left out. |
| csharp | The .NET analyzer rules surfaced by dotnet format | ENG-CS-TLS-VALIDATION-DISABLED follows CA5359, ENG-CS-SQL-STRING-BUILD follows CA2100, ENG-CS-UNSAFE-BINARY-FORMATTER follows the CA2300 family, ENG-CS-WEAK-CRYPTO follows CA5350 and CA5351, and ENG-CS-NONCRYPTO-RANDOM follows CA5394. |
| sql | sqlfluff | sqlfluff ships 81 rules in 12 categories (aliasing, ambiguous, capitalisation, convention, layout, references, structure, and dialect families). The pack takes the statement safety subset a script linter can state outright; sqlfluff's capitalisation consistency and parse-based reference and structure rules stay left out below. |
| react | ESLint with eslint-plugin-react and eslint-plugin-jsx-a11y | ENG-REACT-DANGEROUSLY-SET-INNERHTML is react/no-danger, ENG-REACT-BLANK-TARGET-NO-NOOPENER is react/jsx-no-target-blank, ENG-REACT-INDEX-AS-KEY is react/no-array-index-key, and the lifecycle and legacy render rules follow react/no-deprecated. |

## Shapes the pattern primitive cannot express honestly

These were considered and deliberately not written:

* A Go `if err != nil` block with an empty body. The block can
  sit any number of lines after the condition and can hold
  comments that are real handling, so a regex window either
  misses most cases or flags handled errors. The honest Go
  subset, `_ = err`, is covered by ENG-GO-ERROR-DISCARDED.
* A Python `print(` call left as debug output. Print is a normal
  output channel in scripts and there is no reliable textual
  sign that a given call sits outside a main guard, so the pack
  covers the debugger entry points instead.
* A Rust `println!` or `dbg!` debug rule. Both are common in
  legitimate command line output, and `dbg!` in particular is
  usually removed by the compiler warnings pass long before a
  run check matters. The pack covers todo! and unimplemented!
  instead, which are never legitimate in shipped code.
* A Rust swallowed error rule over `.unwrap_or_default()`. It is
  a common deliberate defaulting idiom, so flagging it would be
  mostly noise. The pack covers the statement level `.ok();`
  discard instead, which has no legitimate reading.

Second wave (0.36.126), considered and not written:

* Any AST or dataflow check for the eight new languages
  (unused variables, unreachable code, taint from input to
  sink, definite assignment). The workbench engine pins
  tree-sitter grammars only for Go, JavaScript, Python,
  Rust, and TypeScript; there is no grammar to port for
  HTML, PHP, C, Java, C++, C#, or SQL, and the ast_taint
  primitive has no grammar to read for them. All eight
  packs are pattern-only (plus html_dom for HTML), and no
  rule below pretends to follow data flow.
* A general inline event handler rule for HTML (any element
  carrying an onclick, onload, and so on attribute). The
  pattern primitive cannot exclude one element, so the rule
  would double-flag every img onerror that the web pack's
  ENG-DOM-INLINE-ONERROR-INJECT already reports, and
  html_dom evaluates one named element at a time, so it
  cannot say "any element". The img form stays covered by
  the seed rule.
* An HTML form rule for a password field inside a GET form.
  It needs two elements correlated (the form's method and
  a descendant input's type), and html_dom evaluates one
  element at a time with no view of the tree.
* HTML label and control association checks (a label whose
  for names no control, a control with no label). Same
  reason: cross-element correlation is outside html_dom.
* A PHP prepared-statement-absence rule (a query call with
  no prepare anywhere in the file). The pattern guards test
  the matched text only, never the whole file, so "no
  prepare in this file" cannot be stated; and a file can
  legitimately run a parameterless query. The pack covers
  the positive shapes instead: interpolation, concatenation,
  and mysql_query.
* A PHP XSS rule over echo of a superglobal. echo of a
  variable that holds escaped or server-built markup is a
  normal template shape, and the pattern cannot tell an
  escaped value from a raw one, so the rule would be mostly
  noise. The pack covers the input side (include, extract,
  unserialize, shell) where the shape is unambiguous.
* C and C++ memory error rules (memcpy with a wrong length,
  use after free, double free, missing null checks). All of
  them need dataflow or type knowledge. The packs cover the
  call shapes that are wrong on their face: the unbounded
  string functions, width-less %s, tmpnam and mktemp, and a
  variable used as a printf format.
* A C or C++ rand() rule. rand is the wrong generator for
  tokens and the right one for games, shuffles, and tests,
  and the text cannot say which job a call is doing. The
  C# pack does carry the Random rule because CA-style
  guidance treats System.Random in service code as the
  common case; the C family has no such convention.
* Java string equality with ==, raw type use, and
  SimpleDateFormat sharing. The first two need type
  information the pattern primitive does not have; the
  third needs to know which threads reach the field.
* C++ ownership rules (raw new without a matching delete,
  iterator invalidation, returning a reference to a local).
  All need dataflow or type knowledge.
* React rules of hooks and effect dependency checks. They
  need call order and dataflow analysis over the component,
  which no ported primitive performs. The pack covers the
  textual shapes only.
* SQL dynamic execution rules (EXEC or sp_executesql over a
  built string, EXECUTE IMMEDIATE). The shapes differ per
  dialect and the honest subset is already the injection
  story told by the language packs that build the SQL.
* A SQL statement with no terminating semicolon for the
  no-WHERE rules, recorded with those rules above.
* HTMLHint's absence and structure rules: doctype-first,
  title-require, tag-pair, id-unique, attr-no-duplication,
  and spec-char-escape. The primitives fire on matches,
  never on absences, and html_dom reads one element at a
  time, so a missing doctype, a missing title, an unpaired
  tag, or a repeated id cannot be stated honestly.
* sqlfluff's capitalisation rules. A keyword's case is only
  wrong relative to the file's own convention, so the check
  needs whole-file consistency analysis; a pattern can only
  impose one house case, which would misstate the tool.
* PHPStan and Psalm checks for PHP. They run type inference
  and taint tracking over a parsed program; no pattern
  states them.
* cppcheck's dataflow findings for C and C++ (null
  dereference, memory leaks, uninitialized values, buffer
  overruns proven by index analysis). Same dataflow limit
  as the AST entry above; the flawfinder function-name
  subset is what text can state.
