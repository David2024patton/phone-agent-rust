// The review queue board (TODO T-H.23): the ranking rule
// in plain words at the top, then the ranked cards grouped
// under their band headings. An empty queue is one calm
// line, never a blank page.
//
// Platform-free like queue_card.dart: items and callbacks
// come in, widgets come out. The screen owns loading,
// errors, and refresh.

import 'package:flutter/material.dart';

import '../../queue_models.dart';
import '../../theme/app_theme.dart';
import 'queue_card.dart';

class QueueBoard extends StatelessWidget {
  const QueueBoard({
    super.key,
    required this.items,
    required this.rule,
    required this.now,
    this.busyPendingId = '',
    this.onStart,
    this.onRecheck,
    this.onOpenRun,
    this.onSeen,
  });

  final List<QueueItem> items;

  /// The ranking rule sentence, from the server when it
  /// sent one, else the client constant.
  final String rule;

  /// The clock reading the cards' age lines use.
  final DateTime now;

  /// The pending id whose start or re-check is in flight,
  /// so its card disables its action buttons. Empty when
  /// nothing is in flight.
  final String busyPendingId;

  final void Function(QueueItem item)? onStart;
  final void Function(QueueItem item)? onRecheck;
  final void Function(QueueItem item)? onOpenRun;
  final void Function(QueueItem item)? onSeen;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    if (items.isEmpty) {
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 48),
        child: Center(
          child: Text(
            'Nothing is waiting on review.',
            style: theme.textTheme.bodyLarge?.copyWith(
              color: AppColors.muted,
            ),
          ),
        ),
      );
    }
    final groups = groupQueueItems(items);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            const Padding(
              padding: EdgeInsets.only(top: 2),
              child: Icon(Icons.info_outline, size: 16, color: AppColors.muted),
            ),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                rule.isNotEmpty ? rule : kQueueRankingRule,
                style: theme.textTheme.bodySmall?.copyWith(
                  color: AppColors.muted,
                ),
              ),
            ),
          ],
        ),
        const SizedBox(height: 20),
        for (var g = 0; g < groups.length; g++) ...<Widget>[
          if (g > 0) const SizedBox(height: 24),
          Text(
            groups[g].heading,
            style: theme.textTheme.titleMedium?.copyWith(
              fontWeight: FontWeight.w700,
            ),
          ),
          const SizedBox(height: 10),
          for (var i = 0; i < groups[g].items.length; i++) ...<Widget>[
            if (i > 0) const SizedBox(height: 12),
            QueueCard(
              item: groups[g].items[i],
              now: now,
              busy: groups[g].items[i].pendingId.isNotEmpty &&
                  groups[g].items[i].pendingId == busyPendingId,
              onStart: onStart == null
                  ? null
                  : () => onStart!(groups[g].items[i]),
              onRecheck: onRecheck == null
                  ? null
                  : () => onRecheck!(groups[g].items[i]),
              onOpenRun: onOpenRun == null
                  ? null
                  : () => onOpenRun!(groups[g].items[i]),
              onSeen:
                  onSeen == null ? null : () => onSeen!(groups[g].items[i]),
            ),
          ],
        ],
      ],
    );
  }
}
