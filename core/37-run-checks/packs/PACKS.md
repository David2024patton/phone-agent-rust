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

Total: 60 rules. 25 converted seed rules, 35 new rules, and 1 seed
rule excluded (see below).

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
