# Critic Log

Every repo keeps a critic log. This folder is the Critic Workbench's copy:
the repo's permanent critic log, and it doubles as training data. Every
critic panel run appends one JSONL record per finding to critic-log.jsonl
and one readable entry per run to CRITIC_LOG.md.

## Files

- `critic-log.jsonl`: one JSON record per finding, one record per line. This
  file is training data: finding, prescribed fix, and outcome, in the shape
  the Glimmer dataset work already uses.
- `CRITIC_LOG.md`: the readable copy of the same records, regenerated from
  the JSONL. When the two disagree, the JSONL wins.

## Record format

Each record is a single JSON object with these fields:

- `ts`: when the finding was recorded (ISO 8601 with timezone).
- `repo`: the repository the panel judged.
- `panel`: which panel produced the finding (date, panel size, and the exact
  release or head judged).
- `critic`: which critic raised it, with its area.
- `severity`: critical, high, medium, or low.
- `category`: the kind of finding (tenancy and auth, verdict integrity,
  coverage honesty, and so on).
- `target`: the file, module, route, or surface the finding is about.
- `finding`: what is wrong, in plain words.
- `evidence`: the proof the critic cited: a measurement, a code path, or an
  observed behavior.
- `prescribed_fix`: the fix the critic prescribed.
- `fix_status`: `open` until the fix lands, then `fixed`. A finding the
  program deliberately defers is `parked`, with the reason named in its
  landing note in CRITIC_LOG.md. Records are never deleted.
- `fix_commit`: the commit that landed the fix, or null while open.
- `recheck`: `zero` when the recheck passes (the gate result or the test
  that proves the fix), otherwise null.
- `train`: a training row in the exact Glimmer dataset shape,
  {"messages": [system, user, assistant]}. The user message is the thing as
  the critic found it: the target, the evidence, and the finding stated as
  found not compliant, with the reason. The assistant message is the fix:
  the prescribed fix when the record is written, replaced by the fix as
  actually applied once the fix lands.
- `train_ready`: true only when `fix_status` is `fixed` and `recheck` is
  `zero`. Open and parked records are drafts, never training rows.

## Rules

- Append-only. A new panel appends new records. Existing records are never
  rewritten; when a fix lands, only that record's `fix_status`,
  `fix_commit`, `recheck`, and `train_ready` fields are filled in, and its
  `train` assistant message is replaced by the fix as applied. The finding
  itself never changes. The JSONL feeds a training run directly, no
  conversion step.
- Every panel run appends its findings, including the closing panel of a fix
  program.
- A landing that fixes findings updates their records in the same commit
  series, so the log always matches the code.
