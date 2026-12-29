# packdispatch

The pack pipeline's run-start orchestration (Lane D,
pack-fed program, 2026-12-09): the module that turns a repo
run into a pack-fed run.

## What it does, in order

1. Reads the pipeline switch (internal/packroute) as a
   checked caller: a corrupt stored setting or a store read
   failure refuses the run; either opt-out layer routes the
   run to the legacy path with the layer named on its
   record.
2. Looks up the run's judge on the judgefit shelf by
   identity (kind, base URL, model). No fit, a fit with no
   slice budget, or a fit whose own verdict refuses slice
   audits each refuse by name. The pipeline never auto-fits.
3. Runs the shelf's drift check. Drift refuses with the
   DRIFT lines; a failed check refuses as a failed check
   (judgefit leaves the stored state untouched; a failed
   check is not a verdict). The drift check runs before the
   build because the build's slice budget comes from the
   fit it validates.
4. Prepares the judged checkout through the Checkout seam
   (the run path owns the clone and its auth) and builds
   the pack with internal/packbuild: FULL_REPO for a whole
   repo run, SLICE over the run's folder scope, DIFF for a
   diff run at the checkout's base ref. On a refetching
   resume whose record already carries a bundle, it reloads
   that bundle instead of rebuilding; a missing bundle
   refuses by name, never a silent rebuild.
5. Asks the calibration gate (internal/calib) for its
   Decide verdict and applies the correction factor to
   every slice: a factor-corrected slice over the budget
   the pack was cut to refuses by name rather than
   dispatching over budget. The pipeline never
   auto-calibrates; Decide's refusals are the run's
   refusals.
6. Runs the sandbox stage's baseline gates (empty patch)
   against the checkout and records the outcome (passed,
   failed, unavailable, bypassed) beside the pack
   provenance. The stage never blocks a verdict; no stage
   wired records unavailable.
7. Reads the pack's slices from the bundle store, in
   order, and returns them with the full provenance set.

## Seams

Every dependency is a narrow interface in packdispatch.go
(Switcher, Builder, Bundles, Shelf, Gate, Stage,
CheckoutProvider), so the run path wires the production
modules and tests fake them all. The module imports no
store and no runexec: the run path maps the returned
Result onto the run's stored pack record.

## Refusals

A refusal is a *Refusal with a stable Kind (the
Refusal... constants in packdispatch.go). The run settles
with the refusal named in its failure reason; no refusal
falls back to the legacy path silently.
