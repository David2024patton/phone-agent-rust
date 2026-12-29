import 'package:flutter/material.dart';

import '../run_models.dart';
import '../theme/app_theme.dart';
import 'app_card.dart';

// The stage board: one run drawn as the chain of boxes it flows
// through, in the order the pipeline runs them, each box carrying
// the state the record proves for that stage (T-H.21).
//
// The server records most stages on the run. Three it does not
// record as state, panel, evidence, and verdict, so the board
// derives those from the run's own fields: the per-critic states,
// the recorded drops count, the run status, and the failure
// reason. The derivation is unconditional (gate fix round 12,
// 2026-12-05): records written while the server still seeded the
// three carry waiting placeholders for them, and a recorded entry
// used to win over the derivation, so finished runs drew those
// boxes from the seed instead of from the record's facts. Runs
// recorded before the board existed carry no stages at all; for
// those, intake counts as done (the run exists), fetch and flatten
// count as done once the run's progress passed 10 or the run is
// terminal, and the stages nobody can prove read as skipped with
// "not recorded for this run" rather than a guessed state.

// One resolved board box: a stage id, its plain label, the status
// it renders in (waiting, running, done, failed, skipped), and the
// one-line detail under the label, empty when there is nothing
// honest to say.
class StageBoardEntry {
  const StageBoardEntry({
    required this.id,
    required this.label,
    required this.status,
    required this.detail,
  });

  final String id;
  final String label;
  final String status;
  final String detail;
}

// Board order and labels, the closed set the server records.
// Survey, relation, and baseline joined with the relation map
// wave (T-H.22): survey after route, and the relation map and
// clean baseline boxes after the cross-check.
const List<(String, String)> _stageSpecs = <(String, String)>[
  ('intake', 'Intake'),
  ('fetch', 'Fetch'),
  ('flatten', 'Flatten'),
  ('route', 'Route'),
  ('survey', 'Survey'),
  ('scripts', 'Scripts'),
  ('panel', 'Panel'),
  ('evidence', 'Evidence gate'),
  ('verdict', 'Verdict'),
  ('crosscheck', 'Cross-check'),
  ('relation', 'Relation map'),
  ('baseline', 'Clean baseline'),
  ('file_email', 'File and email'),
];

const String _notRecordedDetail = 'not recorded for this run';

// Resolve every box for a run, in board order. A recorded stage
// wins over a derivation, with one exception: panel, evidence,
// and verdict are always derived, never read wholesale from a
// recorded entry, so neither the old seeded placeholders nor the
// local acquire's recorded wait mark can shadow the states the
// record proves. The evidence derivation reads exactly one
// recorded fact (reliability gate fix round 3, 2026-12-05): a
// skipped entry with a non-empty detail is the server's verify
// stand-down note, and it outranks the drops derivation. The
// cross-check box is left out entirely when it resolves to
// skipped and the run has no companion: a single-source run has
// no cross-check to show.
List<StageBoardEntry> buildStageBoardEntries(RunRecord run) {
  final Map<String, RunStageState> recorded = <String, RunStageState>{
    for (final RunStageState stage in run.stages)
      stage.id.trim().toLowerCase(): stage,
  };
  final List<StageBoardEntry> entries = <StageBoardEntry>[];
  for (final (String id, String label) in _stageSpecs) {
    final bool derived = id == 'panel' || id == 'evidence' || id == 'verdict';
    final RunStageState? stage = derived ? null : recorded[id];
    final StageBoardEntry entry;
    if (stage != null) {
      entry = StageBoardEntry(
        id: id,
        label: label,
        status: stage.statusKey,
        detail: stage.detail,
      );
    } else {
      entry = switch (id) {
        'panel' => _derivePanel(run, label),
        'evidence' => _deriveEvidence(run, label, recorded[id]),
        'verdict' => _deriveVerdict(run, label),
        'intake' => StageBoardEntry(
            id: id,
            label: label,
            status: 'done',
            detail: '',
          ),
        'fetch' || 'flatten' => _deriveFetchFlatten(run, id, label),
        'route' => _deriveRoute(run, label),
        _ => _deriveTail(run, id, label),
      };
    }
    if (id == 'crosscheck' &&
        entry.status == 'skipped' &&
        !run.hasCompanion) {
      continue;
    }
    entries.add(entry);
  }
  return entries;
}

// The panel box from the per-critic states: the seated critics on
// the record are the panel, so the detail counts them rather than
// assuming five.
StageBoardEntry _derivePanel(RunRecord run, String label) {
  final List<RunCriticState> critics = run.critics;
  final int doneCount = critics.where((RunCriticState c) => c.isDone).length;
  final String detail = critics.isEmpty
      ? ''
      : '$doneCount of ${critics.length} critics done';
  final String status;
  if (runStatusIsFailed(run.status) &&
      critics.any((RunCriticState c) => c.isFailed)) {
    status = 'failed';
  } else if (critics.isNotEmpty && doneCount == critics.length) {
    status = 'done';
  } else if (runStatusIsCompleted(run.status) && critics.isEmpty) {
    status = 'done';
  } else if (runStatusIsActive(run.status) &&
      (critics.any((RunCriticState c) => c.isRunning) ||
          doneCount > 0 ||
          critics.any((RunCriticState c) => c.percent > 0))) {
    status = 'running';
  } else {
    status = 'waiting';
  }
  return StageBoardEntry(id: 'panel', label: label, status: status, detail: detail);
}

// The evidence gate box from the recorded drops count. A recorded
// count (zero included) means the gate ran; no count on a terminal
// run means the gate's result was never recorded for it. One
// recorded fact outranks the drops derivation (reliability gate
// fix round 3, 2026-12-05): when the findings verification stood
// down because the local judge speed guard stopped the run, the
// server records the evidence stage as skipped with the reason
// (noteVerifyThrashStop), and the box must show that stand-down,
// not a clean done. The check is deliberately narrow, exactly
// the note's shape: skipped status AND a non-empty detail.
// Ordinary runs carry no recorded evidence entry at all (the
// stage is derived, never seeded since the pipeline lane), and
// legacy records carry only the old seeded waiting placeholder,
// which this check does not honor, so every ordinary and legacy
// shape derives exactly as before.
StageBoardEntry _deriveEvidence(RunRecord run, String label, RunStageState? recordedNote) {
  if (!runStatusIsTerminal(run.status)) {
    return StageBoardEntry(id: 'evidence', label: label, status: 'waiting', detail: '');
  }
  if (recordedNote != null &&
      recordedNote.statusKey == 'skipped' &&
      recordedNote.detail.trim().isNotEmpty) {
    return StageBoardEntry(
      id: 'evidence',
      label: label,
      status: 'skipped',
      detail: recordedNote.detail,
    );
  }
  if (run.dropsRecorded) {
    return StageBoardEntry(
      id: 'evidence',
      label: label,
      status: 'done',
      detail: '${run.drops} findings dropped by the gates',
    );
  }
  return StageBoardEntry(
    id: 'evidence',
    label: label,
    status: 'skipped',
    detail: _notRecordedDetail,
  );
}

// The verdict box from the run status alone: a finished run has a
// verdict in its report, a failed run shows the first line of its
// recorded reason, and a blocked run never reached a verdict. The
// completed wording points at the report WITHOUT claiming the
// panel completed (gate fix round 2, 2026-12-04): done no longer
// implies the completeness predicate server-side (findings lost
// in the final store flush land done, and legacy done runs carry
// no critic states), and the run payload carries no completeness
// or verdict fact the board could honestly repeat, so the board
// asserts only what the status itself proves.
StageBoardEntry _deriveVerdict(RunRecord run, String label) {
  if (runStatusBlockedByKey(run.status)) {
    return StageBoardEntry(id: 'verdict', label: label, status: 'skipped', detail: '');
  }
  if (runStatusIsCompleted(run.status)) {
    return StageBoardEntry(
      id: 'verdict',
      label: label,
      status: 'done',
      detail: 'verdict in the report',
    );
  }
  if (runStatusIsFailed(run.status)) {
    final String firstLine = run.failureReason.split('\n').first.trim();
    return StageBoardEntry(
      id: 'verdict',
      label: label,
      status: 'failed',
      detail: firstLine,
    );
  }
  return StageBoardEntry(id: 'verdict', label: label, status: 'waiting', detail: '');
}

// Fetch and flatten on a record with no recorded stages: both sit
// early in the pipeline, so progress past 10 or any terminal state
// proves they finished.
StageBoardEntry _deriveFetchFlatten(RunRecord run, String id, String label) {
  final bool done = run.progress > 10 || runStatusIsTerminal(run.status);
  return StageBoardEntry(
    id: id,
    label: label,
    status: done ? 'done' : 'waiting',
    detail: '',
  );
}

// The route box when the stage itself was not recorded but the
// inventory was: the inventory is the proof the router ran, and
// its top languages make the detail line.
StageBoardEntry _deriveRoute(RunRecord run, String label) {
  final RunRouteInventory? route = run.route;
  if (route != null) {
    final List<RunRouteCount> top = route.byLanguage.take(3).toList();
    final String detail = top.isEmpty
        ? '${route.totalFiles} files'
        : top
            .map((RunRouteCount c) => '${_displayKey(c.key)} ${c.files} files')
            .join(', ');
    return StageBoardEntry(id: 'route', label: label, status: 'done', detail: detail);
  }
  return _deriveTail(run, 'route', label);
}

// Stages with no other proof source (scripts, crosscheck,
// survey, relation, baseline, file_email, and route without an
// inventory): on a terminal run an unrecorded stage reads as
// skipped with the plain note; while the run is live it has
// simply not been reached yet.
StageBoardEntry _deriveTail(RunRecord run, String id, String label) {
  if (runStatusIsTerminal(run.status)) {
    return StageBoardEntry(
      id: id,
      label: label,
      status: 'skipped',
      detail: _notRecordedDetail,
    );
  }
  return StageBoardEntry(id: id, label: label, status: 'waiting', detail: '');
}

String _displayKey(String key) {
  final String trimmed = key.trim();
  if (trimmed.isEmpty) {
    return trimmed;
  }
  return trimmed[0].toUpperCase() + trimmed.substring(1);
}

class StageBoard extends StatelessWidget {
  const StageBoard({super.key, required this.run});

  final RunRecord run;

  @override
  Widget build(BuildContext context) {
    final List<StageBoardEntry> entries = buildStageBoardEntries(run);
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        if (constraints.maxWidth >= 700) {
          return Wrap(
            spacing: 6,
            runSpacing: 10,
            crossAxisAlignment: WrapCrossAlignment.center,
            children: <Widget>[
              for (int i = 0; i < entries.length; i++) ...<Widget>[
                _StageTile(entry: entries[i], fixedWidth: true),
                if (i < entries.length - 1) const _StageArrow(),
              ],
            ],
          );
        }
        return Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            for (int i = 0; i < entries.length; i++) ...<Widget>[
              _StageTile(entry: entries[i], fixedWidth: false),
              if (i < entries.length - 1) const _StageDropArrow(),
            ],
          ],
        );
      },
    );
  }
}

class _StageArrow extends StatelessWidget {
  const _StageArrow();

  @override
  Widget build(BuildContext context) {
    return const Icon(
      Icons.arrow_forward,
      size: 18,
      color: AppColors.faint,
    );
  }
}

class _StageDropArrow extends StatelessWidget {
  const _StageDropArrow();

  @override
  Widget build(BuildContext context) {
    return const Padding(
      padding: EdgeInsets.symmetric(vertical: 4),
      child: Center(
        child: Icon(
          Icons.arrow_downward,
          size: 18,
          color: AppColors.faint,
        ),
      ),
    );
  }
}

class _StageTile extends StatelessWidget {
  const _StageTile({required this.entry, required this.fixedWidth});

  final StageBoardEntry entry;
  final bool fixedWidth;

  @override
  Widget build(BuildContext context) {
    final Widget card = AppCard(
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          _StageStatusIcon(status: entry.status),
          const SizedBox(width: 10),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisSize: MainAxisSize.min,
              children: <Widget>[
                Text(
                  entry.label,
                  style: Theme.of(context).textTheme.titleSmall,
                ),
                if (entry.detail.isNotEmpty) ...<Widget>[
                  const SizedBox(height: 2),
                  Text(
                    entry.detail,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: Theme.of(context).textTheme.bodySmall,
                  ),
                ],
              ],
            ),
          ),
        ],
      ),
    );
    if (fixedWidth) {
      return SizedBox(width: 150, child: card);
    }
    return card;
  }
}

class _StageStatusIcon extends StatelessWidget {
  const _StageStatusIcon({required this.status});

  final String status;

  @override
  Widget build(BuildContext context) {
    switch (status) {
      case 'done':
        return const Icon(
          Icons.check_circle,
          color: AppColors.success,
          size: 22,
        );
      case 'running':
        return const SizedBox(
          width: 22,
          height: 22,
          child: Center(
            child: SizedBox(
              width: 16,
              height: 16,
              child: CircularProgressIndicator(strokeWidth: 2),
            ),
          ),
        );
      case 'failed':
        return const Icon(
          Icons.error_outline,
          color: AppColors.danger,
          size: 22,
        );
      case 'skipped':
        return const Icon(
          Icons.skip_next_outlined,
          color: AppColors.faint,
          size: 22,
        );
      default:
        return const Icon(
          Icons.schedule_outlined,
          color: AppColors.faint,
          size: 22,
        );
    }
  }
}
