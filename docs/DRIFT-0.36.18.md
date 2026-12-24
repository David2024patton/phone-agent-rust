# DRIFT 0.36.18: NG10 release R4, the reasoning CEL
evaluator crate

Shipped 2026-12-23 as versionName 0.36.18, versionCode
62, through pull request #7 under the PR flow. Branch
release/0.36.18, cut from phase1-chat-apk at fdc999e
(the 0.36.13 merge) in its own worktree, merged last
in the parallel wave, after 0.36.17.

This release is one new module and nothing else:
core/28-reasoning-cel (package pa-reasoning-cel), plus
the workspace member line that carries it. Nothing
calls the evaluator yet, no production path is
touched, and the app behaves exactly as 0.36.17 did.
The custom reasoning editor (NG10 release R5) is its
first caller. The specification is section 6 of the
NG10 plan (scratch/ng10-plan/NG10-PLAN.md); the
original under port is llm/ReasoningMapping.kt,
llm/ReasoningDefaults.kt, and agent/CustomReasoning.kt
in the AndroidHarness source.

## The spike, and the branch it picked

The plan's build-or-adopt rule was fixed in advance:
adopt the cel crate (cel-rust) behind a wrapper if
every bound in plan section 6.3 can be enforced in
the crate or in the wrapper; if any load-bearing
bound cannot be enforced around it, write the
bounded subset interpreter in the same crate, with
the same public surface either way.

The spike ran against cel 0.10.0 (fetched fresh from
crates.io; its dependency tree includes antlr4rust).
What a wrapper CAN enforce around it: the two
expression length checks before parsing, the parse
node count (its AST types are public and walkable),
the result size and depth checks after evaluation,
and our own program cache in front. What it cannot:

- Parse recursion depth (64 in the original). The
  crate exposes no depth option, and its parser
  overflows the stack on deeply nested input.
  Reproduced during the spike: a generated
  expression of 200,000 nested parentheses aborts
  the process (SIGABRT, "thread main has overflowed
  its stack"). A wrapper-side source scan could only
  approximate the ANTLR recursion, not bound it.
  This bound is load-bearing: without it, a hostile
  mapping expression crashes the whole app process
  instead of failing with a plain error.
- Comprehension iterations (1,000). Its evaluator
  resolves comprehensions (objects.rs) with no
  iteration limit parameter or hook of any kind.
- Regex program size (1,000). Its matches function
  compiles patterns through regex::Regex::new at the
  regex crate's default size limit; a wrapper cannot
  reach inside that call.

So the spike landed on the plan's pre-decided second
branch: the subset interpreter in this crate. The
spike scratch project is kept at
scratch/cel-spike-r4 outside the repo.

## The subset, and how each bound is enforced

The language: literals (null, bool, int, uint,
double, string, bytes), the one variable
reasoningLevel, list and map construction, indexing
and field selection, ternary, equality and ordering
comparisons, in, logical operators, arithmetic with
checked integer math, string and list concatenation,
and the functions dyn, size, contains, startsWith,
endsWith. That covers every expression the original's
own machinery produces (the inherited mappings), with
room to spare. Comprehensions and regex are not in
the language at all, so their bounds (1,000
iterations, 1,000 program size) hold by construction:
an expression reaching for them is refused at parse,
never evaluated loosely. Any other construct outside
the subset is refused the same way.

Every bound is a named constant in the crate's
config.rs, with a Bounds struct a caller can use to
override individual values:

- MAX_EXPRESSION_CHARS 8,192 code points and
  MAX_EXPRESSION_UTF16_UNITS 8,192. The original
  checks both (its CEL code point option, and its
  Kotlin String.length gate, which counts UTF-16
  units); this crate checks both, before the cache.
- MAX_PARSE_DEPTH 64. One step is charged per nested
  expression position (parentheses, a ternary
  branch, a list element, a map key or value, an
  index operand, a call argument, a unary operand);
  flat operator chains charge none. The parser's own
  stack use stays within a small multiple of the
  bound, so the refusal always lands before the
  stack is leaned on.
- MAX_PARSE_NODES 2,048. Every literal, identifier,
  operator application, ternary, list, map, index,
  selection, and call counts one, plus its children
  as their own nodes (a map's keys and values count;
  the entry itself does not).
- PROGRAM_CACHE_CAPACITY 16, access ordered, eldest
  evicted, keyed by expression text plus the parse
  bounds that shape the tree.
- MAX_RESULT_CHARS 32,768, counted as UTF-16 units
  of the serialized result, mirroring the original's
  String.length on its result object.
- MAX_RESULT_DEPTH 32, charged exactly as the
  original's toJson depth parameter: the result value
  converts at depth 0, each nesting level below it
  adds one, a node past 32 is refused.
- MAX_ERROR_CHARS 500: surfaced errors are the
  prefix "Reasoning mapping: " plus the inner reason
  cut to the bound, with "Invalid expression" as the
  empty-message fallback, as in the original.
- MAX_COMPREHENSION_ITERATIONS 1,000 and
  MAX_REGEX_PROGRAM_SIZE 1,000 are named in the same
  config, documented as enforced by construction, so
  an extension that adds either feature wires its
  cap from the same place.

The refusal strings the plan pins are the original's
exact words: "Mapping must be at most 8,192
characters.", "The CEL expression must return a JSON
object.", "Mapping result is too large.", "Mapping
result is too deeply nested.", "JSON numbers must be
finite.", "JSON object keys must be strings.",
"Mapping must contain only JSON values.". Refusals
that are this crate's own (parse failures, unknown
names and functions, no such key, type errors,
division by zero, the depth and node refusals) carry
plain inner wording of ours under the same prefix.
The two caller-side refusals from the plan (the
local-model refusal and the no-inherited-mapping
refusal) belong to the validate caller's context,
which lands with R5; this crate's validate is the
plan's validate(expression, levels): evaluate
against every level, first failure refuses.

## Choices the plan left to this build

- The merge function lives in this crate. The plan
  allowed it either here or in 16-cloud-brain; this
  release's scope was the new crate alone, so merge
  ships here (recursive merge, nested objects merge,
  everything else replaces, explicit null deletes),
  and R5 calls it from here.
- The thinking_mapping_* values from plan section
  5.3 are not added to core/01-config in this
  release, for the same scope reason. They live as
  this crate's named constants and Bounds fields,
  which is the seam the R5 wiring will feed the
  settings into.
- size() on a string counts Unicode code points.
  CEL implementations differ here (cel-go counts
  bytes); the choice is recorded so R5 can revisit
  it if a live mapping ever depends on it. Nothing
  in the inherited corpus uses size().
- Logical operators short-circuit: when the left
  side decides the result, the right side is not
  evaluated and its errors do not surface. Full CEL
  has subtler error-absorption rules; the inherited
  expressions never rely on them, and the simpler
  rule is the one a mapping author would predict.
- Duplicate keys in a map literal are refused at
  evaluation ("Duplicate map key."), as CEL refuses
  them.
- dyn() is the identity, as it is semantically in
  the original (it steers the CEL type checker,
  which this crate does not have).

## Proof

Tests only, per the plan's R4 proof design. 44 crate
tests, all green:

- Corpus (16): every inherited expression shape from
  ReasoningDefaults.kt, built exactly as the
  original builds it (the budget map generated by
  the same budgetFor rules), evaluated at every
  ladder level plus on/enabled and custom levels,
  with the expected JSON written out: router budget
  (including the dyn branch and the no-such-key
  refusal for a custom level), router toggle, router
  effort, compat toggle, compat graded with the
  Z.ai and Moonshot extras, compat plain effort,
  Responses, Anthropic adaptive in its Claude,
  deepseek-key, and no-display variants, Anthropic
  budget, Gemini budget and effort, the user mapping
  from the plan's R5 proof drive, and validate
  covering every level.
- Bounds (12): each bound at its edge and one past
  it (length in both measures, parse depth, parse
  nodes, result depth, result size at its seam,
  error truncation), the conversion refusals in the
  original's words, the non-object refusal,
  comprehension and regex refusals, unknown name
  and function refusals, and a 4,000-paren nesting
  refused by the depth bound rather than the stack.
  One honest note: subset expressions cannot amplify
  a result past the default 32,768 (no
  comprehensions, no shared references to repeat a
  large value), so the result size check is pinned
  at its seam with a tightened Bounds over the same
  code path, not through a full-size expression.
- Merge (6): null deletes, nested merge, wholesale
  replacement, object over scalar, absent-key null,
  inputs unmodified.
- Fuzz style (4): 3,000 random token-soup
  expressions, 500 random byte inputs, 300 random
  nestings (depths past the cap must refuse), and a
  determinism check across the cache. No panics.
- In-crate unit tests (6): wire normalization folds
  (the CustomReasoning.wire table) and cache
  eviction, access refresh, and bounds keying.

Gates on the combined state and the release facts
(APK bytes, hashes, test totals for the whole
workspace) are recorded in STATUS.md with the
publish, as usual. The emulator proof for this
release is the standard install-and-launch sanity
capture only: no behavior changes, and this DRIFT
says so rather than dressing it up.

## What this does not do

- NG10 stays open. R4 is the evaluator alone; R5
  (the custom reasoning editor and the request-time
  merge) is what closes the row, and the plan's
  drift-guard test (evaluated inherited patch equals
  natively built patch, per family and level) lands
  with R5, where both forms exist to compare.
- No 01-config settings, no JNI, no shell changes.
- The inherited CEL strings as data
  (ReasoningDefaults' expression forms) land with
  R5's reasoning_defaults work, not here; this
  crate's corpus pins their behavior from the test
  side so R5 builds against a proven evaluator.
