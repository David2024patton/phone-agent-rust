// Run detail labels: part of the run detail library
// (modularity lane, Lane 8, Critic 8, record 65).
part of '../runs_detail.dart';

// Shared run presentation helpers, used by the detail screen and the runs
// list so a status reads identically in both places.
class RunStatusChip extends StatelessWidget {
  const RunStatusChip({super.key, required this.status});

  final String status;

  @override
  Widget build(BuildContext context) {
    if (runStatusBlockedByKey(status)) {
      return const StatusChip(
        label: 'Panel offline',
        color: AppColors.warn,
        backgroundColor: AppColors.warnSoft,
        icon: Icons.key_off_outlined,
      );
    }
    if (runStatusIsActive(status)) {
      return StatusChip(
        label: runStatusLabel(status),
        color: AppColors.accentText,
        backgroundColor: AppColors.accentSoft,
        icon: Icons.hourglass_top_outlined,
      );
    }
    if (runStatusIsFailed(status)) {
      return StatusChip(
        label: runStatusLabel(status),
        color: AppColors.danger,
        backgroundColor: AppColors.dangerSoft,
        icon: Icons.error_outline,
      );
    }
    if (runStatusIsCompleted(status)) {
      return StatusChip(
        label: runStatusLabel(status),
        color: AppColors.success,
        backgroundColor: AppColors.successSoft,
        icon: Icons.check_circle_outline,
      );
    }
    return StatusChip(
      label: runStatusLabel(status),
      color: AppColors.muted,
      backgroundColor: AppColors.surfaceRaised,
      icon: Icons.circle_outlined,
    );
  }
}

// The stored verdict as a chip beside the status chip in the
// run header (Critic 6 record 47): the ship word the server
// recorded at completion, colored by what the word means.
// SHIP is a clean pass, SHIP AFTER FIXES passes with work
// outstanding, FIX FIRST blocks, and UNVERIFIED or NO VERDICT
// say plainly that no ship call exists for this run.
class RunVerdictChip extends StatelessWidget {
  const RunVerdictChip({super.key, required this.verdict});

  final String verdict;

  @override
  Widget build(BuildContext context) {
    final String word = verdict.trim().toUpperCase();
    switch (word) {
      case 'SHIP':
        return StatusChip(
          label: 'Verdict: $word',
          color: AppColors.success,
          backgroundColor: AppColors.successSoft,
          icon: Icons.verified_outlined,
        );
      case 'SHIP AFTER FIXES':
        return StatusChip(
          label: 'Verdict: $word',
          color: AppColors.warn,
          backgroundColor: AppColors.warnSoft,
          icon: Icons.handyman_outlined,
        );
      case 'FIX FIRST':
        return StatusChip(
          label: 'Verdict: $word',
          color: AppColors.danger,
          backgroundColor: AppColors.dangerSoft,
          icon: Icons.report_outlined,
        );
      default:
        return StatusChip(
          label: 'Verdict: $word',
          color: AppColors.muted,
          backgroundColor: AppColors.surfaceRaised,
          icon: Icons.info_outlined,
        );
    }
  }
}

IconData runSourceIcon(String sourceType) {
  switch (sourceType.trim().toLowerCase()) {
    case 'repo':
      return Icons.folder_copy_outlined;
    case 'text':
      return Icons.notes_outlined;
    case 'url':
    default:
      return Icons.link_outlined;
  }
}

String runSourceTypeLabel(String sourceType) {
  switch (sourceType.trim().toLowerCase()) {
    case 'repo':
      return 'Repository';
    case 'text':
      return 'Pasted text';
    case 'url':
      return 'Web page';
    default:
      return sourceType.isEmpty ? 'Run' : sourceType;
  }
}

Color severityColor(String severity) {
  switch (severity.trim().toLowerCase()) {
    case 'critical':
    case 'high':
      return AppColors.danger;
    case 'medium':
    case 'med':
      return AppColors.warn;
    case 'low':
      return AppColors.accentText;
    default:
      return AppColors.muted;
  }
}

Color severitySoftColor(String severity) {
  switch (severity.trim().toLowerCase()) {
    case 'critical':
    case 'high':
      return AppColors.dangerSoft;
    case 'medium':
    case 'med':
      return AppColors.warnSoft;
    case 'low':
      return AppColors.accentSoft;
    default:
      return AppColors.surfaceRaised;
  }
}

String prettyLensName(String lens) {
  final String pretty = lens
      .trim()
      .replaceAll('_', ' ')
      .replaceAll('-', ' ')
      .replaceAll(RegExp(r'\s+'), ' ');
  if (pretty.isEmpty) {
    return 'General';
  }
  return pretty[0].toUpperCase() + pretty.substring(1);
}

// The closed finding category set, in the order category report
// sections read. The server owns the vocabulary; this list and
// prettyCategoryName are the one place the app orders and names the
// raw values for the reader.
const List<String> findingCategoryOrder = <String>[
  'claims',
  'code',
  'security',
  'compliance',
  'prompt-injection',
  'ux',
  'visual',
  'growth',
];

String prettyCategoryName(String category) {
  switch (category.trim().toLowerCase()) {
    case 'claims':
      return 'Claims';
    case 'code':
      return 'Code';
    case 'security':
      return 'Security';
    case 'compliance':
      return 'Compliance';
    case 'prompt-injection':
      return 'Prompt injection';
    case 'ux':
      return 'UX';
    case 'visual':
      return 'Visual';
    case 'growth':
      return 'Growth';
    default:
      return prettyLensName(category);
  }
}

// Display name for a walker viewport, mirroring the labels the
// exported reports use for the same captures.
String walkViewportLabel(String name) {
  switch (name.trim().toLowerCase()) {
    case 'desktop':
      return 'Desktop';
    case 'tablet':
      return 'Tablet';
    case 'phone':
      return 'Phone';
    default:
      return prettyLensName(name);
  }
}

// Title-case one word for a chip label: the severity vocabulary
// is lowercase ("high"), the label reads "High". Empty input is
// the unspecified bucket.
String titleCaseWord(String word) {
  final String clean = word.trim().toLowerCase();
  if (clean.isEmpty) {
    return 'Unspecified';
  }
  return clean[0].toUpperCase() + clean.substring(1);
}

// How many of the five critics raised a claim, in plain words.
String criticsLabel(int critics) {
  if (critics >= 5) {
    return 'All 5 critics';
  }
  if (critics < 0) {
    return '0 of 5 critics';
  }
  return '$critics of 5 critics';
}

// Strip any markup still riding in an evidence quote. The server
// strips tags before grouping; this is the belt-and-braces pass
// so a stray tag from an older payload never renders as text.
String stripHtmlTags(String text) {
  return text
      .replaceAll(RegExp(r'<[^>]*>'), ' ')
      .replaceAll(RegExp(r'\s+'), ' ')
      .trim();
}

String formatConfidence(double value) {
  if (value == value.roundToDouble()) {
    return value.toInt().toString();
  }
  return value.toStringAsFixed(1);
}

String formatRunDate(DateTime? value) {
  if (value == null) {
    return 'time not recorded';
  }
  final DateTime local = value.toLocal();
  const List<String> months = <String>[
    'Jan',
    'Feb',
    'Mar',
    'Apr',
    'May',
    'Jun',
    'Jul',
    'Aug',
    'Sep',
    'Oct',
    'Nov',
    'Dec',
  ];
  final int hour12 = local.hour % 12 == 0 ? 12 : local.hour % 12;
  final String minute = local.minute.toString().padLeft(2, '0');
  final String suffix = local.hour >= 12 ? 'PM' : 'AM';
  return '${months[local.month - 1]} ${local.day}, ${local.year} at $hour12:$minute $suffix';
}
