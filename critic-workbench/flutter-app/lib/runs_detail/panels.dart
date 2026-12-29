// Run detail panels: part of the run detail library
// (modularity lane, Lane 8, Critic 8, record 65).
part of '../runs_detail.dart';

// The blocked state is a first-class render, never an error: the run is
// saved, the panel simply cannot work until the server has its key.
class _BlockedPanel extends StatelessWidget {
  const _BlockedPanel();

  @override
  Widget build(BuildContext context) {
    return AppCard(
      color: AppColors.warnSoft,
      borderColor: AppColors.warn,
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.key_off_outlined,
                color: AppColors.warn,
                size: 23,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  'Panel offline',
                  style: Theme.of(context).textTheme.titleLarge,
                ),
              ),
            ],
          ),
          const SizedBox(height: 10),
          const Text(
            'Panel offline: the MiMo key is not configured on the server yet.',
            style: TextStyle(
              color: AppColors.text,
              fontSize: 15,
              height: 1.55,
            ),
          ),
          const SizedBox(height: 8),
          const Text(
            'This run is saved. It is not a pass and not a failure: the five critics never ran. Once the key is configured on the server, start a new run for this source.',
            style: TextStyle(
              color: AppColors.muted,
              fontSize: 14,
              height: 1.55,
            ),
          ),
        ],
      ),
    );
  }
}

// Live progress for an active run: the overall bar plus one bar
// per critic, all rendered from the run's recorded stage state
// (the server writes each critic's state as the panel actually
// moves: a critic starts, a section returns). Nothing here is
// animated or estimated; the view polls the run every two
// seconds and the bars move only when the record does. Runs
// recorded before per-critic state landed carry no critics list
// and show the overall bar alone.
class _ProgressPanel extends StatelessWidget {
  const _ProgressPanel({required this.run});

  final RunRecord run;

  @override
  Widget build(BuildContext context) {
    final int overall = run.progress.clamp(0, 100);
    return AppCard(
      padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 26),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              const SizedBox(
                width: 24,
                height: 24,
                child: CircularProgressIndicator(strokeWidth: 2.4),
              ),
              const SizedBox(width: 16),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      'The panel is working',
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                    const SizedBox(height: 6),
                    const Text(
                      'The source is being flattened and the five critics are reviewing it. This view refreshes on its own every two seconds.',
                      style: TextStyle(
                        color: AppColors.muted,
                        fontSize: 14,
                        height: 1.5,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
          const SizedBox(height: 20),
          _ProgressBarRow(
            label: 'Overall',
            stateWord: '$overall%',
            percent: overall,
            strong: true,
          ),
          if (run.critics.isNotEmpty) ...<Widget>[
            const SizedBox(height: 14),
            for (final RunCriticState critic in run.critics) ...<Widget>[
              _ProgressBarRow(
                label: 'Critic ${critic.id}',
                stateWord: critic.label,
                percent: critic.percent.clamp(0, 100),
                failed: critic.isFailed,
                detail: critic.activityLine,
              ),
              const SizedBox(height: 10),
            ],
          ],
        ],
      ),
    );
  }
}

class _CollapsibleStageBoard extends StatefulWidget {
  const _CollapsibleStageBoard({required this.run});

  final RunRecord run;

  @override
  State<_CollapsibleStageBoard> createState() => _CollapsibleStageBoardState();
}

class _CollapsibleStageBoardState extends State<_CollapsibleStageBoard> {
  late bool _expanded = !runStatusIsCompleted(widget.run.status);
  bool _userToggled = false;

  @override
  void didUpdateWidget(covariant _CollapsibleStageBoard oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (!_userToggled &&
        !runStatusIsCompleted(oldWidget.run.status) &&
        runStatusIsCompleted(widget.run.status)) {
      _expanded = false;
    }
  }

  @override
  Widget build(BuildContext context) {
    final List<StageBoardEntry> entries = buildStageBoardEntries(widget.run);
    final int doneCount =
        entries.where((StageBoardEntry e) => e.status == 'done').length;
    final int failedCount =
        entries.where((StageBoardEntry e) => e.status == 'failed').length;
    final String summary = failedCount > 0
        ? '$doneCount of ${entries.length} done, $failedCount failed'
        : '$doneCount of ${entries.length} stages done';

    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => setState(() {
              _userToggled = true;
              _expanded = !_expanded;
            }),
            child: Row(
              children: <Widget>[
                const Icon(
                  Icons.linear_scale_outlined,
                  color: AppColors.accent,
                  size: 20,
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(
                        'Pipeline stages',
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                      const SizedBox(height: 2),
                      Text(
                        summary,
                        style: const TextStyle(
                          color: AppColors.muted,
                          fontSize: 12,
                        ),
                      ),
                    ],
                  ),
                ),
                TextButton.icon(
                  onPressed: () => setState(() {
                    _userToggled = true;
                    _expanded = !_expanded;
                  }),
                  icon: Icon(
                    _expanded ? Icons.expand_less : Icons.expand_more,
                    size: 18,
                  ),
                  label: Text(_expanded ? 'Collapse' : 'Expand'),
                ),
              ],
            ),
          ),
          if (_expanded) ...<Widget>[
            const SizedBox(height: 14),
            StageBoard(run: widget.run),
          ],
        ],
      ),
    );
  }
}

// The panel's final state on a finished run: auto-collapses when all
// critics are done so finished runs stay compact and scannable.
class _CriticSummaryCard extends StatefulWidget {
  const _CriticSummaryCard({required this.run});

  final RunRecord run;

  @override
  State<_CriticSummaryCard> createState() => _CriticSummaryCardState();
}

class _CriticSummaryCardState extends State<_CriticSummaryCard> {
  late bool _expanded =
      widget.run.critics.any((RunCriticState c) => c.isFailed);

  @override
  Widget build(BuildContext context) {
    final List<RunCriticState> critics = widget.run.critics;
    final int doneCount = critics.where((RunCriticState c) => c.isDone).length;
    return AppCard(
      padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => setState(() => _expanded = !_expanded),
            child: Row(
              children: <Widget>[
                const Icon(
                  Icons.groups_outlined,
                  color: AppColors.accent,
                  size: 20,
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(
                        'The panel',
                        style: Theme.of(context).textTheme.titleMedium,
                      ),
                      const SizedBox(height: 2),
                      Text(
                        '$doneCount of ${critics.length} critics done',
                        style: const TextStyle(
                          color: AppColors.muted,
                          fontSize: 12,
                        ),
                      ),
                    ],
                  ),
                ),
                TextButton.icon(
                  onPressed: () => setState(() => _expanded = !_expanded),
                  icon: Icon(
                    _expanded ? Icons.expand_less : Icons.expand_more,
                    size: 18,
                  ),
                  label: Text(_expanded ? 'Collapse' : 'Expand'),
                ),
              ],
            ),
          ),
          if (_expanded) ...<Widget>[
            const SizedBox(height: 14),
            for (final RunCriticState critic in critics) ...<Widget>[
              _ProgressBarRow(
                label: 'Critic ${critic.id}',
                stateWord: critic.label,
                percent: critic.percent.clamp(0, 100),
                failed: critic.isFailed,
                detail: critic.activityLine,
              ),
              const SizedBox(height: 10),
            ],
          ],
        ],
      ),
    );
  }
}

// One labelled progress bar: name, state word, and the bar
// itself at the recorded percent. A bar with a detail line
// (a running critic's unit and call start, from the critic
// state's activity line) renders it under the bar, aligned
// with the bar's left edge.
class _ProgressBarRow extends StatelessWidget {
  const _ProgressBarRow({
    required this.label,
    required this.stateWord,
    required this.percent,
    this.strong = false,
    this.failed = false,
    this.detail = '',
  });

  final String label;
  final String stateWord;
  final int percent;
  final bool strong;
  final bool failed;
  final String detail;

  @override
  Widget build(BuildContext context) {
    final Widget row = Row(
      children: <Widget>[
        SizedBox(
          width: 64,
          child: Text(
            label,
            style: TextStyle(
              color: AppColors.text,
              fontSize: 13,
              fontWeight: strong ? FontWeight.w700 : FontWeight.w600,
            ),
          ),
        ),
        Expanded(
          child: ClipRRect(
            borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
            child: LinearProgressIndicator(
              value: percent / 100,
              minHeight: strong ? 10 : 8,
              backgroundColor: AppColors.surface,
              color: failed ? AppColors.danger : AppColors.accent,
            ),
          ),
        ),
        const SizedBox(width: 10),
        SizedBox(
          width: 74,
          child: Text(
            stateWord,
            textAlign: TextAlign.right,
            style: TextStyle(
              color: failed ? AppColors.danger : AppColors.muted,
              fontSize: 12.5,
              fontWeight: FontWeight.w600,
            ),
          ),
        ),
      ],
    );
    if (detail.isEmpty) {
      return row;
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        row,
        Padding(
          padding: const EdgeInsets.only(left: 74, top: 3),
          child: Text(
            detail,
            style: const TextStyle(color: AppColors.muted, fontSize: 12),
          ),
        ),
      ],
    );
  }
}

class _FailedPanel extends StatelessWidget {
  const _FailedPanel({required this.run, required this.onRetry});

  final RunRecord run;
  final VoidCallback onRetry;

  @override
  Widget build(BuildContext context) {
    return AppCard(
      color: AppColors.dangerSoft,
      borderColor: AppColors.danger,
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.error_outline,
                color: AppColors.danger,
                size: 23,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  'This run failed',
                  style: Theme.of(context).textTheme.titleLarge,
                ),
              ),
            ],
          ),
          const SizedBox(height: 10),
          Text(
            run.failureReason.isNotEmpty
                ? run.failureReason
                : 'The panel did not finish this run and recorded no findings. Refresh to check for a newer state, or start a new run from the Runs tab.',
            style: const TextStyle(
              color: AppColors.muted,
              fontSize: 14,
              height: 1.55,
            ),
          ),
          const SizedBox(height: 16),
          OutlinedButton.icon(
            onPressed: onRetry,
            icon: const Icon(Icons.refresh, size: 18),
            label: const Text('Refresh'),
          ),
        ],
      ),
    );
  }
}
