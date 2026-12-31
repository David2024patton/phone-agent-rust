# DRIFT 0.36.133: match the original's per-reply output budget

## What this release is

David's order of 2026-12-31 00:59 EST: "Raise ours
to 32,768 to match." The match target is the
original AndroidHarness's shipped reply cap, read in
its source at David's asking: `AppSettings`
carries `DEFAULT_MAX_OUTPUT = 32_768`
(SettingsRepository.kt), a user setting the
original validates in the range 1..1,000,000
(SettingsBackup.kt). 0.36.132 had raised our cap
from 1024 to 8192 the same night; this release
takes it the rest of the way to the original's
number.

Base: main at 21092ec (0.36.132 records). Version
0.36.133, versionCode 124.

## What changed

- `pa_config::DEFAULT_MAX_TOKENS`: 8192 to 32768.
  The constant is the one named source of the
  shipped default (0.36.132), so everything that
  read it follows with no further edits: the
  settings default itself, all four wire builders
  through the value the shell passes, the
  Anthropic builder's no-cap fallback (an alias of
  the constant since 0.36.132), and the local
  engine through `Core.nativeMaxTokens`. No other
  budget moves: `compaction_summary_max_tokens`
  stays 4096, the probe budgets stay 16 each, the
  thinking ladder's reasoning budgets are
  untouched.
- store.rs load upgrade, extended: a stored
  `max_tokens` of exactly 1024 (the pre-0.36.132
  shipped default, for phones that never ran
  0.36.132) upgrades to the current default on
  load, and a stored 8192 (0.36.132's own shipped
  default, written out in the whole-file settings
  JSON of any phone that ran it) now upgrades the
  same way. Both follow the untouched-default
  pattern the store already uses (the pre-0.29.0
  identity core, the pre-0.36.8 feed address). Any
  other stored value stands exactly as the user
  set it.
- Tests: the config defaults test pins 32768; the
  store tests pin both upgrades (stored 1024 loads
  as 32768, stored 8192 loads as 32768) and the
  respect (stored 3000 loads as 3000); the
  stream.rs wire test keeps its shape against the
  new default, pinning the shipped value at 32768
  and that all four wire builders emit the
  setting's value.

## The clamp check

The brief asked for every validation or clamp on
`max_tokens` to be checked and fixed if it would
cap or reject 32768. Read in this cycle:

- Settings store (core/01-config): `max_tokens`
  is a bare `u32` field on `Settings`, filled by
  serde from the JSON file. There is no validate
  or clamp step for it anywhere in the crate.
- Settings-tool catalog (core/29-tools-settings):
  the `max_tokens` row is a plain unsigned integer
  kind with a description and no choice list; the
  change path's `normalize` checks only that the
  value is a whole number and not negative. No
  range.
- Workspace harness.json (core/29-workspace-config):
  workspace values layer onto the same `Settings`
  struct and take effect verbatim; that crate's
  own tests write 1, 4096, and 8192 and read them
  back exactly, which is the behavior proof that
  no clamp sits on this road either.
- Context sheet (ContextSheet.java): display only.
  It reads `Core.nativeMaxTokens()` into a value
  card; it validates nothing.

Nothing caps the value below 32768 and nothing
rejects it, so no clamp fix was needed. On the
upper bound: our code has no upper-bound concept
for `max_tokens` at all today (the field's only
ceiling is the `u32` range itself). The original's
1..1,000,000 validation range is a property of its
settings backup checker, not a clamp our code has
a counterpart for, so per the brief no ceiling was
invented here. If a bound is ever wanted, it
belongs in its own release as a named constant,
not smuggled into this one.

## Honest limits

- The load upgrade cannot tell an untouched
  default from a cap a user set to exactly that
  number by hand: a stored 1024 or a stored 8192
  is the same number either way. The upgrade fires
  on both, including one set deliberately after
  this release, so exactly 1024 and exactly 8192
  are the two values that cannot be stored durably
  across a restart. Every other value can. That is
  the honest cost of the house pattern, the same
  trade the feed-address upgrade and 0.36.132's own
  upgrade already make, recorded here rather than
  hidden.
- The budget is a request ceiling, not a promise,
  as in 0.36.132: a door with a smaller window or
  its own cap still rules its side, and the local
  engine still lowers the request to fit the
  model's fit record. What changed is the number
  the app walks in asking for: now the same number
  the original asks for.

## Renumbering

The Linux environment study
(docs/campaign/study-linux-environment-backend-2026-12-30.md)
cut its five releases as 0.36.133 to 0.36.137,
assuming 0.36.132 was the last release before the
series. This job took 0.36.133, so the series
shifts to 0.36.134 to 0.36.138. A one-line
correction rides in this release's records commit
so the study note does not lie.
