import 'package:flutter/material.dart';

import '../theme/app_theme.dart';

class StatusChip extends StatelessWidget {
  const StatusChip({
    super.key,
    required this.label,
    required this.color,
    required this.backgroundColor,
    this.icon,
  });

  final String label;
  final Color color;
  final Color backgroundColor;
  final IconData? icon;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 11, vertical: 7),
      decoration: BoxDecoration(
        color: backgroundColor,
        borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
        border: Border.all(color: color.withAlpha(110), width: 1.6),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          if (icon != null) ...<Widget>[
            Icon(icon, size: 14, color: color),
            const SizedBox(width: 6),
          ],
          Text(
            label,
            style: TextStyle(
              color: color,
              fontSize: 12,
              fontWeight: FontWeight.w800,
              height: 1,
            ),
          ),
        ],
      ),
    );
  }
}

// The chip a diff run carries in lists and headers (T-H.22):
// it marks the run as a review of one change, not of a whole
// repo. Cyan family, from the theme only.
class DiffChip extends StatelessWidget {
  const DiffChip({super.key});

  @override
  Widget build(BuildContext context) {
    return const StatusChip(
      label: 'Diff',
      color: AppColors.accent2,
      backgroundColor: AppColors.accent2Soft,
      icon: Icons.compare_arrows,
    );
  }
}
