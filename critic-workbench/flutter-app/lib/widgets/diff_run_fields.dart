import 'package:flutter/material.dart';

import '../theme/app_theme.dart';
import 'app_input.dart';

// The create form's diff run expansion (T-H.22): for a repo
// source, "Review a change instead" names one change in the
// repo, a pull request number or a base and head ref pair.
// The two namings are mutually exclusive, in this form as on
// the server, and the note under the toggle says so plainly.
// The screen state owns the controllers and the toggle; this
// widget only renders them, which keeps the visibility rules
// testable apart from the screen.
class DiffRunFields extends StatelessWidget {
  const DiffRunFields({
    super.key,
    required this.enabled,
    required this.onToggled,
    required this.prController,
    required this.baseRefController,
    required this.headRefController,
    this.problem,
  });

  final bool enabled;
  final ValueChanged<bool> onToggled;
  final TextEditingController prController;
  final TextEditingController baseRefController;
  final TextEditingController headRefController;
  final String? problem;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Row(
          children: <Widget>[
            const Icon(
              Icons.compare_arrows,
              color: AppColors.accent2,
              size: 20,
            ),
            const SizedBox(width: 10),
            const Expanded(
              child: Text(
                'Review a change instead',
                style: TextStyle(
                  color: AppColors.text,
                  fontSize: 14,
                  fontWeight: FontWeight.w700,
                ),
              ),
            ),
            Switch(
              value: enabled,
              onChanged: onToggled,
            ),
          ],
        ),
        if (enabled) ...<Widget>[
          const SizedBox(height: 6),
          const Text(
            'Judge one change in this repo instead of the whole repo. Give a pull request number or a base and head ref, not both: the two name a change in different ways, and the server refuses a run that carries both.',
            style: TextStyle(
              color: AppColors.muted,
              fontSize: 12.5,
              height: 1.4,
            ),
          ),
          const SizedBox(height: 12),
          TextField(
            controller: prController,
            keyboardType: TextInputType.number,
            style: const TextStyle(color: AppColors.text, fontSize: 16),
            decoration: AppInput.decoration(
              label: 'Pull request number',
              hint: 'Example: 42',
              icon: Icons.numbers_outlined,
            ),
          ),
          const SizedBox(height: 10),
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Expanded(
                child: TextField(
                  controller: baseRefController,
                  style: const TextStyle(color: AppColors.text, fontSize: 16),
                  decoration: AppInput.decoration(
                    label: 'Base ref',
                    hint: 'Example: main',
                    icon: Icons.call_split_outlined,
                  ),
                ),
              ),
              const SizedBox(width: 10),
              Expanded(
                child: TextField(
                  controller: headRefController,
                  style: const TextStyle(color: AppColors.text, fontSize: 16),
                  decoration: AppInput.decoration(
                    label: 'Head ref',
                    hint: 'Example: my-change',
                    icon: Icons.merge_outlined,
                  ),
                ),
              ),
            ],
          ),
          if (problem != null) ...<Widget>[
            const SizedBox(height: 8),
            Text(
              problem!,
              style: const TextStyle(
                color: AppColors.warn,
                fontSize: 12.5,
                height: 1.4,
              ),
            ),
          ],
        ],
      ],
    );
  }
}
