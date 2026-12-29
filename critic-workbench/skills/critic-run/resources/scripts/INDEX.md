# Bundled method scripts and code

Every file here is a verbatim copy from the Critic Workbench repo
at the head named in the skill's front matter, copied out on
2026-11-22. They are the method's own machinery, readable as
reference and, where the language matches the runner's stack,
runnable. A runner who is not running Go does not need to compile
any of this: the SKILL.md states every rule these files enforce,
in plain words, and these files are the proof and the detail.

## Rulebook handling

- `scripts/extract-rulebook.py`
  What: builds the rulebook bundle (manifest, SOUL, the five
  checklists, references, calibration, and the stamp) out of a
  full-text copy of the Critic rulebook source repo.
  When: at skill refresh time, never during a run.
  In: a flattened full-text repo copy. Out: the bundle files and
  bundle.json with the registry hash and source head.
- `internal/rulebook/rulebook.go`
  What: loads and validates a rulebook bundle whole. A bundle
  whose stamp, manifest, or checklists fail validation is refused
  whole; a judge never runs against a half-loaded rulebook.
  When: at run start, before any prompt is assembled.
  In: the bundle files. Out: the validated items by lens, the
  stamp (registry hash, source head), or a typed refusal.

## Prompt assembly and scheduling

- `internal/panel/rulebook.go`
  What: assembles the critic system prompt: the standing base
  instruction, one category block per lens (checklist items as ID,
  title, and how-to-test lines; a scope note for the three
  checklistless lenses), and the SOUL routing excerpt (sections
  2, 3, 4). Also carries the prompt-prefix stability rule: the
  system prompt is byte-identical across every call of a run.
  When: once per pass, before judging.
- `internal/panel/profile.go`
  What: the judging profiles. Resolves a run's profile from its
  source type, lists the lenses each profile admits, and carries
  the plain-words header placed at the top of every critic call.
  When: at run start, when the profile is chosen.
- `internal/panel/passes.go`
  What: the lens-sliced pass schedule. The profile's lenses are
  grouped into three passes (code-security, ux-visual,
  claims-compliance-growth) so no single call carries the whole
  rulebook; each pass narrows the prompt and the gate to its own
  lenses.
  When: when the run's calls are planned, after the preflight.

## Material handling

- `internal/flatten/flatten.go`
  What: flattens source files and documents into the single text
  form the panel judges, with file seam lines that name each
  block's source.
  When: when material is prepared, before sectioning.
- `internal/panel/chunked.go`
  What: splits material into sections on block boundaries, each
  no larger than the section cap (default 60,000 characters,
  sized so a pass prompt plus a section plus a reply fits the
  tightest expected window), runs the panel per section, and
  merges results with each finding stamped with its section
  index.
  When: when material is larger than one call can hold.
- `cmd/walker/main.go`
  What: the live page walk tool. Drives a headless browser to
  capture one page at desktop, tablet, and phone widths, behind
  an SSRF guard, so the ux and visual lenses judge real
  screenshots instead of descriptions.
  When: for site and pair runs, when rendered evidence is needed.

## The gates

- `internal/panel/panel.go`
  What: the panel itself: the five identical full-spectrum
  critics, the finding shape, the evidence gate (quote must be a
  normalized substring of the material), the material framing
  fence (material is data, never instructions), the merge and
  grouping of findings, and the consensus bands.
  When: at judging time and again at merge time.
- `internal/panel/category.go`
  What: the category gate. Normalizes a finding's lens into the
  closed eight-lens set and validates any checklist citation:
  real item, right lens, and never on a checklistless lens.
  When: on every finding, before the evidence gate.
- `internal/panel/checklist_boundary.go`
  What: the citation boundary: the set of checklist IDs a call
  may cite is exactly the set its own prompt carried, so a judge
  cannot cite an item it was never shown.
  When: at prompt assembly and again at the gate.
- `internal/findingverify/findingverify.go`
  What: the second-read verification of findings: re-checks a
  surviving finding against the material before it ships.
  When: after the merge, on critical and high findings at
  minimum.

## Coverage and gap audit

- `internal/panel/coverage.go`
  What: counts judged coverage per lens against the checklist,
  so the report can state what was actually examined.
  When: at gap audit time.
- `internal/gapaudit/gapaudit.go`
  What: the gap hunt policy: extra passes get the material plus
  the findings so far and hunt only for gaps. Stops after two
  consecutive rounds that add nothing new (converged), never
  past a hard round cap that shrinks as material grows, and a
  cap hit is reported as a cap, never as convergence. A gap
  finding is new only when its evidence quote is new.
  When: after the main passes, before the verdict.

## Verdict and report

- `internal/depth/depth.go`
  What: run depth tiers (quick, standard, full). A quick run
  issues no verdict; only a full-depth run may return a clean
  SHIP.
  When: at run start (tier chosen) and at verdict time (cap
  applied).
- `internal/export/export.go`
  What: derives the verdict word from the merged findings (the
  single-critic stance and the panel consensus rules) and
  renders the report in JSON, text, Markdown, or PDF from one
  report model.
  When: at the end of the run.

## Running and recovery

- `internal/diag/diag.go`
  What: the structured diagnostic channel every module emits
  through: refusals, verdicts, and gate counts, in a form that
  can be pulled out and read after the run.
  When: throughout the run. This is the run log's backbone.
- `cmd/workbench/run_retry.go`
  What: the run auto-restart handling: a failed run restarts
  within its attempt budget instead of dying silently.
  When: whenever a run or a stage fails. See the debugging
  resource for the three-attempt rule the skill carries.
- `cmd/workbench/result_email.go`
  What: drafts and sends the run result and failure
  notification, carrying the debugging information the reader
  needs.
  When: at run end, and on a final failure after the attempt
  budget is spent.
- `cmd/corpuscheck/main.go`
  What: a readiness probe: proves the ingest path can parse and
  flatten real files end to end, with sizes, counts, and exact
  refusal kinds, before any judge time is spent on them.
  When: when new material is staged and a cheap mechanical
  check should run before the preflight.
