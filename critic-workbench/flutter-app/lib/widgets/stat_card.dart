import 'package:flutter/material.dart';

import '../theme/app_theme.dart';
import 'app_card.dart';

// One number that matters, on the shared card: a small uppercase
// label in the theme label style, the value in poster weight, and
// an optional sublabel that gives the value its frame (a plan
// limit, a total, a window). Stat grids across screens build from
// this one component instead of hand-rolling a block per screen.
class StatCard extends StatelessWidget {
  const StatCard({
    super.key,
    required this.label,
    required this.value,
    this.sublabel,
  });

  final String label;
  final String value;
  final String? sublabel;

  @override
  Widget build(BuildContext context) {
    final TextTheme textTheme = Theme.of(context).textTheme;
    return AppCard(
      padding: const EdgeInsets.all(20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(label.toUpperCase(), style: textTheme.labelMedium),
          const SizedBox(height: 8),
          Text(
            value,
            style: const TextStyle(
              color: AppColors.text,
              fontSize: 32,
              fontWeight: FontWeight.w900,
              height: 1,
            ),
          ),
          if (sublabel != null) ...<Widget>[
            const SizedBox(height: 8),
            Text(sublabel!, style: textTheme.bodySmall),
          ],
        ],
      ),
    );
  }
}
