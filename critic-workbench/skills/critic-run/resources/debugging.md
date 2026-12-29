# Debugging a critic run

Every critic run ships with debugging from birth, per David's
standing law: diagnostics, structured logs, and a way to pull the
bug information out. A run that cannot say what it did, what it
dropped, and why it stopped is not done.

## The run receipt

Every run writes a receipt before judging starts and completes
it as the run proceeds. The receipt carries:

- Run ID, date and time, and who or what ordered the run.
- The judging model actually used (name and provider), its
  context window in tokens from the run configuration, and the
  run mode: single judge or panel.
- The profile, the depth tier, and the pass plan.
- The rulebook registry hash and the skill version and build
  that supplied it.
- The snapshot: repo heads judged, or the live surface and the
  date and time it was read.
- The preflight numbers, per pass: instruction sheet tokens,
  material tokens per section, total tokens, window tokens, and
  the reply reserve. No judging starts until these are recorded.

## The run log

One structured line per event, through one diagnostic channel
(the bundled `internal/diag/diag.go` is the reference shape).
Log, at minimum:

- Preflight: the counts above, and every slim, split, or route
  change with its fresh count.
- Section boundaries: section index, label (file path or
  heading), character and token size, pass name.
- Every judge call: pass, section, lens set, prompt fingerprint
  (the first 16 hex characters of the prompt's SHA-256, so two
  calls can be proved to have carried the same prefix), reply
  size, and elapsed time.
- Gate results: findings in, findings surviving, and drops
  counted by drop reason, with each dropped finding kept beside
  its reason, never counted and thrown away.
- Retries: attempt number, failure kind, and what changed before
  the next attempt.
- Gap audit: rounds run, new findings per round, and the stop
  reason (converged, round cap, or error).
- Verdict: the word, the basis sentence, and any depth cap
  applied.

## Failure taxonomy

Each failure kind has one first fix. Do not improvise a second
fix before the first has been tried and logged.

1. Prompt overflow. A pass prompt plus its reply reserve reaches
   or exceeds the judging model's window.
   Fix: slim the instruction sheet first (checklist items as
   identifier plus title, with a hard cap on text per check).
   Split the material into smaller sections only when the sheet
   already fits with room to spare. Route that pass to a larger
   window model only when slimming and splitting cannot make it
   fit, and name the route in the receipt. Re-measure after
   every change; judge only on a fresh count that fits. A run
   stopped here is reported as not submitted, never as a
   verdict on the material.
2. Judge stall or timeout. A call returns nothing, or returns
   after the run's patience runs out.
   Fix: treat it as a failed attempt under the auto-restart rule
   below. Log the elapsed time and the last completed section so
   the restart resumes from the checkpoint, not from zero.
3. Malformed findings. The judge's reply is not the findings
   array the contract asks for, or a finding is missing a
   required field.
   Fix: one re-ask with the contract restated and nothing else
   changed. A second malformed reply from the same call is a
   failed attempt under the auto-restart rule. Never hand-repair
   a reply into findings the judge did not state.
4. Evidence-gate mass drops. A large share of one call's
   findings drops on evidence_not_in_material.
   Fix: suspect the material framing first. Check that the
   section the judge saw is byte-identical to the section the
   gate checks against, and that the material was not summarized
   or re-wrapped between the two. A judge inventing quotes drops
   one finding at a time; a framing bug drops them in bulk, and
   the bulk pattern is the tell.
5. Coverage gaps after the gap audit. Checklist items remain
   unjudged after the audit's rounds end.
   Fix: the report names each uncovered item with its reason.
   There is no third round: the cap is the cap. A run whose
   coverage is too thin for a verdict returns UNVERIFIED with
   the coverage counts beside it.
6. Rulebook refusal. The bundle fails validation at load.
   Fix: stop. A judge never runs against a half-loaded rulebook.
   Re-extract the bundle with the bundled extract script and
   compare the registry hash before trying again.
7. Token budget stop. The run reaches its per-run token budget
   mid-flight.
   Fix: the run stops and says so, with the sections judged and
   unjudged both listed. It cannot be finished in place; raise
   the budget deliberately and start a new run, or accept the
   partial coverage and report it as partial.

## The auto-restart rule

David's critic harness rule, carried as part of the method:

- A failed run or test auto-restarts, up to a total of 3
  attempts.
- Each restart changes something the failure named (a slimmed
  sheet, a smaller section, a resumed checkpoint); a restart
  that repeats the same failing shape counts as the same
  attempt, not a new one.
- After the third failure, the run stops and a notification
  goes out. No fourth attempt runs on its own.

The notification carries, at minimum:

- The run ID, the target, the profile, and the judging model.
- The failure kind from the taxonomy above, in plain words.
- The attempt count and what changed on each attempt.
- The last completed stage and section, and the coverage
  reached.
- The preflight numbers from the receipt.
- The drop counts by reason, if judging began.
- The exact error text or refusal the last attempt produced.
- Where the run log and receipt live, so the reader can pull
  the full debugging record without asking.

The bundled `cmd/workbench/run_retry.go` and
`cmd/workbench/result_email.go` are the reference
implementations of the restart handling and the notification.
