import 'package:flutter/material.dart';

import '../theme/app_theme.dart';

class SectionHeading extends StatelessWidget {
  const SectionHeading({
    super.key,
    required this.eyebrow,
    required this.title,
    this.body,
  });

  final String eyebrow;
  final String title;
  final String? body;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Align(
          alignment: Alignment.centerLeft,
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 11, vertical: 6),
            decoration: BoxDecoration(
              color: AppColors.accentSoft,
              borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
              border: Border.all(color: AppColors.accent, width: 1.5),
            ),
            child: Text(
              eyebrow.toUpperCase(),
              style: const TextStyle(
                color: AppColors.accentText,
                fontSize: 12,
                fontWeight: FontWeight.w900,
                letterSpacing: 1.15,
              ),
            ),
          ),
        ),
        SizedBox(height: MediaQuery.sizeOf(context).width < 700 ? 8 : 10),
        Text(
          title,
          style: Theme.of(context).textTheme.headlineMedium?.copyWith(
                fontSize: MediaQuery.sizeOf(context).width < 700 ? 22 : null,
              ),
        ),
        if (body != null) ...<Widget>[
          SizedBox(height: MediaQuery.sizeOf(context).width < 700 ? 8 : 10),
          Text(body!, style: Theme.of(context).textTheme.bodyMedium),
        ],
      ],
    );
  }
}
