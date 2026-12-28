# DRIFT 0.36.75: Loop defaults match the original (KG15, U10)

## What shipped

Parity items KG15 and U10 are CLOSED in this branch.
They are the same subject: the original's loop limits,
and what ours were doing instead. The ledger count
moves 55 to 53 on this branch's base.

## The original, measured

Read in the study clone (source/androidharness) this
cycle:

- data/SettingsRepository.kt: AppSettings.maxIterations
  defaults to DEFAULT_MAX_ITERATIONS, and the constant
  is `const val DEFAULT_MAX_ITERATIONS = 0` with the
  comment "unlimited". The persisted-preference
  fallback is the same constant.
- agent/AgentEngine.kt: `run` takes
  `maxIterations: Int = 0`, documented "Hard cap on
  tool-call iterations; 0 or negative = unlimited."
  The loop guard is
  `if (maxIterations > 0 && iterations++ >= maxIterations)`,
  so at 0 the cap never fires.
- Call sites pass the setting through unchanged, so
  the default that reaches runs is 0, unlimited:
  agent/RunManager.kt (chat runs, resume paths, and
  saved-run restarts all forward the maxIterations
  they were given, sourced from the settings),
  ui/chat/ChatViewModel.kt (settings.maxIterations),
  assistant/AssistantController.kt
  (prefs.maxIterations), automation/AutomationManager.kt
  (settings.maxIterations), and
  telegram/TelegramAgentBridge.kt (prefs.maxIterations).
- The original loop has no step ceiling apart from
  maxIterations, no per-turn token budget, and no
  circle detector. (Its per-task TaskBudget is the
  NG15 feature, user-set per task; not a loop
  default, and untouched here.)

That settles U10 on the measured value: the default
that reaches runs is 0, unlimited.

## Ours before this release

Since 0.15.0 (DRIFT-0.15.0) the loop carried three
ours-only hardening guards, all on by default:

- agent_max_steps = 8 (step ceiling per turn)
- agent_turn_token_budget = 100,000 (per-turn tokens)
- agent_circle_threshold = 3 (identical consecutive
  calls)

## Ours now

Defaults changed in core/01-config (Settings::default),
nothing else about the guards changed:

- agent_max_steps: 8 to 0. 0 means unlimited; this is
  the maxIterations counterpart and now matches the
  original's default exactly.
- agent_turn_token_budget: 100,000 to 0. 0 means
  unlimited.
- agent_circle_threshold: 3 to 0. 0 means the circle
  detector is off.

The loop code in core/07-agent-loop already treated
0 as unlimited or off for all three guards (the step
ceiling check, the budget check, and the circle check
each fire only above 0), so the default change is
the whole behavior change: parity is the default,
and the hardening is opt-in. Setting any of the
three to a positive value in the settings file turns
that guard back on at that value, with the same
plain-words stop reports as before. This also
matches David's standing no-time-limits law: a run
runs until it finishes or he stops it.

NG15's shipped per-task budgets (0.36.31 and
0.36.40) are user-set limits on a task record and
stay exactly as they are; this release is about
loop defaults only.

## Tests

- core/01-config:
  loop_hardening_defaults_are_unlimited_kg15_u10 pins
  all three defaults at 0, and
  agent_defaults_match_phase5_spec now asserts the
  same values.
- core/07-agent-loop:
  default_limits_leave_a_long_circling_run_untouched
  builds its settings from Settings::default() itself
  and drives a scripted run across every old default:
  12 steps (old ceiling 8), the identical tool call
  every time (old circle threshold 3), and a first
  reply reporting 200,000 tokens (old budget
  100,000). The run is stopped by none of them and
  ends only when the model answers with text.
- The opt-in side stays pinned by the existing tests:
  step_ceiling_finishes_with_a_plain_report (ceiling
  set to 2), circle_of_identical_calls_finishes_with_
  a_plain_report (threshold 3 in the test settings),
  and token_budget_finishes_and_the_last_reply_still_
  lands (budget set to 10).

## Gates

- Server tree, hash-verified identical to the
  worktree (sha256 matched on all five changed
  files): cargo test --workspace 1,693 passed,
  0 failed; cargo clippy --workspace --all-targets
  exit 0; cargo fmt --check exit 0. Logs on
  ubuntu-server under /mnt/alphaflux-data/lulu/
  (test-0.36.75-server.log, clippy-0.36.75-server.log,
  fmt-0.36.75-server.log).
- Local full-tree javac exit 0, 389 classes, 8
  pre-existing warnings; log
  scratch/javac-0.36.75.log read directly.
- Local cargo test --workspace did not finish under
  campaign load; the server run on the identical
  tree is the gate of record.

## Server release build

- build-0.36.75.sh on ubuntu-server, tree
  /mnt/alphaflux-data/lulu/build-0.36.75-tree.
- APK 142,006,608 bytes, sha256
  2ba283fd6c242eb45ba26d224b5b4b2b9073ee916d6aeafba986cbba04935482,
  versionCode 118, versionName 0.36.75.
- Signer SHA-256 175b1863... unchanged. All 8 native
  libraries present; readelf sweep clean.

## Emulator proof

Not run this cycle. All code, gates, and the server
release build finished before the 02:00 EST reboot
window (build verified at 01:19 EST). The reboot
itself had not happened by 02:27 EST (server uptime
still 19 days) and the server was saturated by the
parallel campaign (load average above 300), so an
emulator started then would likely have been killed
mid-proof by the pending reboot and could not have
produced a trustworthy result. Port 6014 was
verified free for harness75 before the window. The
long-run behavior is proven by the unit tests above
on the real session code; the in-app long run is
recorded as PHONE-PROOF below with exact end-test
steps.

## PHONE-PROOF remainder

The unit tests prove the loop behavior directly
(the session is transport-free and the scripted
harness drives the real session code). What only a
device can prove is that a real long run in the app
keeps going past 8 steps under the shipped defaults.
End-test steps for David's phone, if the emulator
proof cannot run: install 0.36.75, start a chat run
against any door with a task that takes more than
8 tool steps (for example, ask for a file-by-file
review of a folder), and confirm the run is not
stopped with a step ceiling, budget, or circle
report; it should end with the model's answer or
run until stopped.
