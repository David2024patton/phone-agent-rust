// One review queue card (TODO T-H.23): a pull request, its
// state chip, the next action in plain words, whose move it
// is, its queue age, its stale flag when it has one, and the
// buttons its state allows. The card renders muted once the
// owner has marked the item's run seen; seen never removes
// the card or moves it.
//
// Platform-free like stage_board.dart: no client, no token
// store. The screen wires the callbacks.

import 'package:flutter/material.dart';

import '../../queue_models.dart';
import '../../theme/app_theme.dart';
import 'app_card.dart';
import 'status_chip.dart';

class QueueCard extends StatelessWidget {
  const QueueCard({
    super.key,
    required this.item,
    required this.now,
    this.busy = false,
    this.onStart,
    this.onRecheck,
    this.onOpenRun,
    this.onSeen,
  });

  final QueueItem item;

  /// The clock reading the age line is computed against,
  /// passed in so tests pin the words.
  final DateTime now;

  /// True while a start or re-check for this card is in
  /// flight; the action buttons disable rather than queue a
  /// second tap.
  final bool busy;

  final VoidCallback? onStart;
  final VoidCallback? onRecheck;
  final VoidCallback? onOpenRun;
  final VoidCallback? onSeen;

  @override
  Widget build(BuildContext context) {
    final theme = Theme.of(context);
    final card = AppCard(
      padding: const EdgeInsets.all(18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      '${item.repoShort} #${item.number}',
                      style: theme.textTheme.titleMedium?.copyWith(
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                    const SizedBox(height: 2),
                    Text(
                      item.title.isNotEmpty
                          ? item.title
                          : 'Pull request #${item.number}',
                      style: theme.textTheme.bodyMedium,
                    ),
                    const SizedBox(height: 2),
                    Text(
                      item.author.isNotEmpty
                          ? '${item.repoKey} by ${item.author}'
                          : item.repoKey,
                      style: theme.textTheme.bodySmall?.copyWith(
                        color: AppColors.muted,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 12),
              _chip(),
            ],
          ),
          const SizedBox(height: 12),
          Text(item.nextAction, style: theme.textTheme.bodyLarge),
          const SizedBox(height: 4),
          Row(
            children: <Widget>[
              const Icon(Icons.swap_horiz, size: 16, color: AppColors.muted),
              const SizedBox(width: 6),
              Text(
                item.ballText,
                style: theme.textTheme.bodySmall?.copyWith(
                  color: AppColors.muted,
                ),
              ),
              const SizedBox(width: 16),
              const Icon(Icons.schedule_outlined,
                  size: 16, color: AppColors.muted),
              const SizedBox(width: 6),
              Text(
                queueAgeText(now, item.receivedAt),
                style: theme.textTheme.bodySmall?.copyWith(
                  color: AppColors.muted,
                ),
              ),
            ],
          ),
          if (item.stale) ...<Widget>[
            const SizedBox(height: 8),
            Row(
              children: <Widget>[
                const Icon(Icons.warning_amber_outlined,
                    size: 16, color: AppColors.warn),
                const SizedBox(width: 6),
                Expanded(
                  child: Text(
                    item.staleReason,
                    style: theme.textTheme.bodySmall?.copyWith(
                      color: AppColors.warn,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
              ],
            ),
          ],
          const SizedBox(height: 10),
          Row(
            children: <Widget>[
              const Icon(Icons.open_in_new, size: 14, color: AppColors.faint),
              const SizedBox(width: 6),
              Expanded(
                child: SelectableText(
                  item.githubUrl,
                  style: theme.textTheme.bodySmall?.copyWith(
                    color: AppColors.faint,
                  ),
                ),
              ),
            ],
          ),
          if (item.canStart ||
              item.canRecheck ||
              item.canOpenRun ||
              item.canMarkSeen) ...<Widget>[
            const SizedBox(height: 14),
            Wrap(
              spacing: 10,
              runSpacing: 8,
              children: <Widget>[
                if (item.canStart)
                  ElevatedButton.icon(
                    onPressed: busy ? null : onStart,
                    icon: const Icon(Icons.play_arrow_outlined, size: 18),
                    label: const Text('Start review'),
                  ),
                if (item.canRecheck)
                  ElevatedButton.icon(
                    onPressed: busy ? null : onRecheck,
                    icon: const Icon(Icons.replay_outlined, size: 18),
                    label: const Text('Re-check'),
                  ),
                if (item.canOpenRun)
                  OutlinedButton.icon(
                    onPressed: onOpenRun,
                    icon: const Icon(Icons.description_outlined, size: 18),
                    label: const Text('Open run'),
                  ),
                if (item.canMarkSeen)
                  TextButton.icon(
                    onPressed: onSeen,
                    icon: const Icon(Icons.visibility_outlined, size: 18),
                    label: const Text('Mark seen'),
                  ),
              ],
            ),
          ],
        ],
      ),
    );
    if (!item.seen) {
      return card;
    }
    // Seen cards keep their place and their buttons; they
    // only render muted until a newer run replaces the one
    // the owner looked at.
    return Opacity(opacity: 0.55, child: card);
  }

  Widget _chip() {
    switch (item.state) {
      case kQueueStateWaiting:
        return StatusChip(
          label: item.stateLabel,
          color: AppColors.warn,
          backgroundColor: AppColors.warnSoft,
          icon: Icons.schedule_outlined,
        );
      case kQueueStateRunning:
        return StatusChip(
          label: item.stateLabel,
          color: AppColors.accent2Text,
          backgroundColor: AppColors.accent2Soft,
          icon: Icons.sync,
        );
      case kQueueStateFixesLanded:
        return StatusChip(
          label: item.stateLabel,
          color: AppColors.accentText,
          backgroundColor: AppColors.accentSoft,
          icon: Icons.replay_outlined,
        );
      case kQueueStateNeedsFixes:
        return StatusChip(
          label: item.stateLabel,
          color: AppColors.danger,
          backgroundColor: AppColors.dangerSoft,
          icon: Icons.flag_outlined,
        );
      case kQueueStateClean:
        return StatusChip(
          label: item.stateLabel,
          color: AppColors.success,
          backgroundColor: AppColors.successSoft,
          icon: Icons.check_circle_outlined,
        );
      default:
        return StatusChip(
          label: item.stateLabel,
          color: AppColors.muted,
          backgroundColor: AppColors.surfaceSoft,
        );
    }
  }
}
