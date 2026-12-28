# Study note, 2026-12-22: the original's own feature page

Source: David pasted the AndroidHarness site
(androidharness.pages.dev) and its FEATURES.md in the
Phone Agent room on 2026-12-22. This is the vendor's
marketing layer over the same source the 2026-12-22 drift
sweep read. It contradicts nothing in the sweep; the
source stays the ground truth. Its value is emphasis:
what they think sells, and a few product-level shapes the
source read filed under other names. Mined deltas only;
anything already in DRIFT-SWEEP-2026-12-22.md is not
repeated here. Study material, not a build order.

## Deltas that touch live specs

- **SSH workspaces.** A workspace can live on a remote
  Linux machine; files, diffs, shell, and git all run
  over the connection. This is Phase 14's offload idea
  wearing the original's clothes, and it matches David's
  phone-first doctrine directly: the phone agent reaching
  a computer as its workspace, arms and eyes. When
  Phase 14 gets specced, this shape is the reference.
- **Goal bar vocabulary.** Their goal states are Working,
  Improving, Needs you, Reached, Out of turns, Paused,
  Stopped, shown on a bar with the turn count and parts.
  Phase 19's goal pill should speak this plainly.
- **Let AI find improvements.** When a keep-improving
  goal's user queue empties, a separate read-only AI
  drafts the next improvement list, which the user can
  read and edit. Off by default in theirs. A garnish
  Phase 19 may adopt or refuse on purpose, not a core
  piece.
- **Fallback chains.** Up to four backup models across
  any providers, user-picked, taking over on failure with
  no partial reply resent. Ours (the Router) fails over
  only inside free-shelf selections. Theirs is the
  general shape; the difference is a design choice to
  revisit when router work resumes, recorded here so it
  is a choice and not an oversight.

## New candidate pieces, unpicked

- **A real terminal.** A pseudo-terminal where full
  screen programs work (nano, fzf, REPLs), extra key
  rows, hardware keyboard. Ours runs a plain app shell.
- **Shell privilege routing.** Commands route by rung:
  app shell, Linux toolchain, Shizuku, wireless ADB,
  root, each opt-in, with a shell policy and a secret
  redactor on top. A power ladder for the shell itself,
  a different axis from Phase 8's screen hands.
- **CodeGraph.** A local workspace index so the agent
  follows symbols, callers, and the impact of a change.
  Code-shaped retrieval; rhymes with David's Cortex
  instincts.
- **Settings by asking.** The agent changes settings on
  request, each change landing on a card with before and
  after values and an Undo, and it can build whole
  custom settings sections. This confirms the sweep's
  NEW GAP 31 is an agent surface, not just storage.
- **/btw.** Side questions asked while a run works,
  without steering it. Small, human, cheap.
- **/context with advice.** The context dialog names the
  biggest tool results and suggests how to free space.
  A face for Phase 18's economy work.
- **AH Rumble.** Haptic pulses as a turn moves: thinking,
  tool start, tool done, answer finished. Feel, not
  function; noted because David cares about feel.
