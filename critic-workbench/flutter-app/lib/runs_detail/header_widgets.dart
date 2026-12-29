// Run detail header widgets: part of the run detail library
// (modularity lane, Lane 8, Critic 8, record 65).
part of '../runs_detail.dart';

class _DetailHeader extends StatelessWidget {
  const _DetailHeader({
    required this.onRefresh,
    required this.canExport,
    required this.exportingFormat,
    required this.onExport,
  });

  final VoidCallback? onRefresh;
  final bool canExport;
  final String? exportingFormat;
  final ValueChanged<String> onExport;

  static const List<String> _formats = <String>['txt', 'md', 'pdf', 'json'];

  @override
  Widget build(BuildContext context) {
    final bool wide = MediaQuery.sizeOf(context).width >= 760;
    return Container(
      constraints: const BoxConstraints(minHeight: 72),
      padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 12),
      decoration: const BoxDecoration(
        color: AppColors.background,
        border: Border(
          bottom: BorderSide(
            color: AppColors.border,
            width: AppGeometry.cardBorderWidth,
          ),
        ),
      ),
      child: Row(
        children: <Widget>[
          IconButton(
            onPressed: () => Navigator.of(context).pop(),
            tooltip: 'Close run detail',
            icon: const Icon(Icons.close),
          ),
          const SizedBox(width: 4),
          Expanded(
            child: Text(
              'Run detail',
              maxLines: 1,
              overflow: TextOverflow.ellipsis,
              style: Theme.of(context).textTheme.titleLarge,
            ),
          ),
          if (canExport) ...<Widget>[
            if (wide)
              Row(
                mainAxisSize: MainAxisSize.min,
                children: <Widget>[
                  for (final String format in _formats) ...<Widget>[
                    const SizedBox(width: 6),
                    OutlinedButton.icon(
                      onPressed: exportingFormat == null
                          ? () => onExport(format)
                          : null,
                      style: OutlinedButton.styleFrom(
                        padding: const EdgeInsets.symmetric(
                            horizontal: 10, vertical: 8),
                        minimumSize: Size.zero,
                        tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                      ),
                      icon: exportingFormat == format
                          ? const SizedBox(
                              width: 14,
                              height: 14,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : const Icon(Icons.file_download_outlined, size: 15),
                      label: Text(
                        format.toUpperCase(),
                        style: const TextStyle(fontSize: 12),
                      ),
                    ),
                  ],
                ],
              )
            else
              PopupMenuButton<String>(
                enabled: exportingFormat == null,
                tooltip: 'Download report',
                onSelected: onExport,
                itemBuilder: (BuildContext context) => <PopupMenuEntry<String>>[
                  for (final String format in _formats)
                    PopupMenuItem<String>(
                      value: format,
                      child: Row(
                        children: <Widget>[
                          const Icon(Icons.file_download_outlined, size: 17),
                          const SizedBox(width: 8),
                          Text('Download ${format.toUpperCase()}'),
                        ],
                      ),
                    ),
                ],
                child: Container(
                  padding:
                      const EdgeInsets.symmetric(horizontal: 10, vertical: 7),
                  decoration: BoxDecoration(
                    color: AppColors.surfaceRaised,
                    borderRadius: BorderRadius.circular(10),
                    border: Border.all(color: AppColors.border),
                  ),
                  child: Row(
                    mainAxisSize: MainAxisSize.min,
                    children: <Widget>[
                      exportingFormat != null
                          ? const SizedBox(
                              width: 14,
                              height: 14,
                              child: CircularProgressIndicator(strokeWidth: 2),
                            )
                          : const Icon(Icons.file_download_outlined, size: 16),
                      const SizedBox(width: 6),
                      const Text(
                        'Export',
                        style: TextStyle(
                          fontSize: 12.5,
                          fontWeight: FontWeight.w700,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            const SizedBox(width: 6),
          ],
          IconButton(
            onPressed: onRefresh,
            tooltip: 'Refresh run',
            icon: const Icon(Icons.refresh),
          ),
        ],
      ),
    );
  }
}

int effectiveDurationSeconds(RunRecord run, DateTime now) {
  if (run.durationSec > 0) {
    return run.durationSec;
  }
  final DateTime? started = run.createdAt;
  if (started == null) {
    return 0;
  }
  final DateTime? completed = run.completedAt;
  if (completed != null && completed.isAfter(started)) {
    final int sec = completed.difference(started).inSeconds;
    return sec < 1 ? 1 : sec;
  }
  if (runStatusIsActive(run.status) && now.isAfter(started)) {
    final int sec = now.difference(started).inSeconds;
    return sec < 1 ? 1 : sec;
  }
  return 0;
}

class _TopProgressBar extends StatelessWidget {
  const _TopProgressBar({required this.run, required this.now});

  final RunRecord run;
  final DateTime now;

  @override
  Widget build(BuildContext context) {
    final bool active = runStatusIsActive(run.status);
    final bool done = runStatusIsCompleted(run.status);
    final bool failed = runStatusIsFailed(run.status);
    final bool blocked = runStatusBlockedByKey(run.status);
    final int percent = done ? 100 : run.progress.clamp(0, 100);
    final Color barColor = failed
        ? AppColors.danger
        : blocked
            ? AppColors.warn
            : done
                ? AppColors.success
                : AppColors.accent;
    final int durSec = effectiveDurationSeconds(run, now);
    final String durLabel = formatDurationSec(durSec);

    String stageLine = runStatusLabel(run.status);
    if (active) {
      final List<StageBoardEntry> stages = buildStageBoardEntries(run);
      final StageBoardEntry? current = stages.cast<StageBoardEntry?>().firstWhere(
            (StageBoardEntry? e) => e != null && e.status == 'running',
            orElse: () => null,
          );
      if (current != null) {
        stageLine = current.detail.isNotEmpty
            ? '${current.label}: ${current.detail}'
            : current.label;
      } else if (run.critics.isNotEmpty) {
        final int doneCritics =
            run.critics.where((RunCriticState c) => c.isDone).length;
        stageLine = '$doneCritics of ${run.critics.length} critics done';
      }
    } else if (done && durLabel.isNotEmpty) {
      stageLine = 'Completed in $durLabel';
    }

    return Container(
      width: double.infinity,
      padding: const EdgeInsets.symmetric(horizontal: 20, vertical: 10),
      decoration: const BoxDecoration(
        color: AppColors.surface,
        border: Border(
          bottom: BorderSide(
            color: AppColors.border,
            width: AppGeometry.cardBorderWidth,
          ),
        ),
      ),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1040),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Row(
                children: <Widget>[
                  Text(
                    '$percent%',
                    style: TextStyle(
                      color: barColor,
                      fontSize: 13,
                      fontWeight: FontWeight.w800,
                    ),
                  ),
                  const SizedBox(width: 10),
                  Expanded(
                    child: Text(
                      stageLine,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 12.5,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ),
                  if (durLabel.isNotEmpty) ...<Widget>[
                    const SizedBox(width: 10),
                    Container(
                      padding: const EdgeInsets.symmetric(
                          horizontal: 8, vertical: 3),
                      decoration: BoxDecoration(
                        color: AppColors.surfaceRaised,
                        borderRadius: BorderRadius.circular(8),
                        border: Border.all(color: AppColors.border),
                      ),
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: <Widget>[
                          const Icon(
                            Icons.timer_outlined,
                            size: 13,
                            color: AppColors.muted,
                          ),
                          const SizedBox(width: 4),
                          Text(
                            durLabel,
                            style: const TextStyle(
                              color: AppColors.text,
                              fontSize: 12,
                              fontWeight: FontWeight.w700,
                            ),
                          ),
                        ],
                      ),
                    ),
                  ],
                ],
              ),
              const SizedBox(height: 6),
              ClipRRect(
                borderRadius: BorderRadius.circular(6),
                child: LinearProgressIndicator(
                  value: percent / 100,
                  minHeight: 7,
                  backgroundColor: AppColors.surfaceSoft,
                  valueColor: AlwaysStoppedAnimation<Color>(barColor),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _RunHeaderCard extends StatelessWidget {
  const _RunHeaderCard({required this.run, required this.now});

  final RunRecord run;
  final DateTime now;

  @override
  Widget build(BuildContext context) {
    final String durLabel =
        formatDurationSec(effectiveDurationSeconds(run, now));
    final String modeLabel = run.mode.trim().toLowerCase() == 'single'
        ? '1 critic'
        : '5 critics';
    final String depthLabel = run.depth.trim().isEmpty
        ? ''
        : '${titleCaseWord(run.depth)} depth';

    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Container(
                width: 44,
                height: 44,
                decoration: BoxDecoration(
                  color: AppColors.accentSoft,
                  borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
                  border: Border.all(color: AppColors.accent, width: 2),
                ),
                child: Icon(
                  runSourceIcon(run.sourceType),
                  color: AppColors.text,
                  size: 21,
                ),
              ),
              const SizedBox(width: 13),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      runSourceTypeLabel(run.sourceType),
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                    const SizedBox(height: 4),
                    Text(
                      durLabel.isEmpty
                          ? 'Started ${formatRunDate(run.createdAt)}'
                          : 'Started ${formatRunDate(run.createdAt)} | Duration $durLabel',
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 12.5,
                        height: 1.35,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 10),
              Column(
                crossAxisAlignment: CrossAxisAlignment.end,
                children: <Widget>[
                  RunStatusChip(status: run.status),
                  if (run.verdict.trim().isNotEmpty) ...<Widget>[
                    const SizedBox(height: 8),
                    RunVerdictChip(verdict: run.verdict),
                  ],
                ],
              ),
            ],
          ),
          const SizedBox(height: 12),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              _DiffPill(label: modeLabel),
              if (depthLabel.isNotEmpty) _DiffPill(label: depthLabel),
              if (durLabel.isNotEmpty) _DiffPill(label: 'Duration: $durLabel'),
            ],
          ),
          if (run.verdictBasis.trim().isNotEmpty) ...<Widget>[
            const SizedBox(height: 12),
            Text(
              run.verdictBasis,
              style: const TextStyle(
                color: AppColors.muted,
                fontSize: 13,
                height: 1.5,
              ),
            ),
          ],
          const SizedBox(height: 14),
          const Text(
            'SOURCE',
            style: TextStyle(
              color: AppColors.muted,
              fontSize: 11,
              fontWeight: FontWeight.w700,
              letterSpacing: 0.7,
            ),
          ),
          const SizedBox(height: 5),
          SelectableText(
            run.source.isEmpty ? 'No source recorded.' : run.source,
            style: const TextStyle(
              color: AppColors.text,
              fontSize: 14,
              height: 1.5,
            ),
          ),
          if (run.isDiff) ...<Widget>[
            const SizedBox(height: 12),
            Row(
              children: <Widget>[
                const DiffChip(),
                const SizedBox(width: 10),
                Text(
                  run.diffLabel,
                  style: const TextStyle(
                    color: AppColors.accent2Text,
                    fontSize: 13.5,
                    fontWeight: FontWeight.w700,
                    height: 1.4,
                  ),
                ),
              ],
            ),
          ],
        ],
      ),
    );
  }
}
