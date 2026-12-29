// Dashboard leaf widgets: part of the dashboard library
// (modularity lane, Lane 8, Critic 8, record 65).
part of '../dashboard_screen.dart';

class _ProfileAvatar extends StatelessWidget {
  const _ProfileAvatar({
    required this.bytes,
    required this.initials,
    required this.color,
  });

  final Uint8List? bytes;
  final String initials;
  final Color color;

  @override
  Widget build(BuildContext context) {
    if (bytes != null && bytes!.isNotEmpty) {
      return ClipOval(
        child: Image.memory(
          bytes!,
          width: 64,
          height: 64,
          fit: BoxFit.cover,
        ),
      );
    }
    return Container(
      width: 64,
      height: 64,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: color.withAlpha(46),
        shape: BoxShape.circle,
        border: Border.all(color: color, width: 2),
      ),
      child: Text(
        initials,
        style: TextStyle(
          color: color,
          fontSize: 22,
          fontWeight: FontWeight.w700,
        ),
      ),
    );
  }
}

class _ColorSwatch extends StatelessWidget {
  const _ColorSwatch({
    required this.color,
    required this.label,
    required this.selected,
    required this.onTap,
  });

  final Color color;
  final String label;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: label,
      child: InkWell(
        onTap: onTap,
        customBorder: const CircleBorder(),
        child: Container(
          width: 40,
          height: 40,
          decoration: BoxDecoration(
            color: color,
            shape: BoxShape.circle,
            border: Border.all(
              color: selected ? AppColors.text : color.withAlpha(120),
              width: selected ? 3 : 1.5,
            ),
          ),
          child: selected
              ? const Icon(Icons.check, color: AppColors.background, size: 20)
              : null,
        ),
      ),
    );
  }
}

class _WebsiteRow extends StatelessWidget {
  const _WebsiteRow({required this.entry});

  final WebsiteEntry entry;

  @override
  Widget build(BuildContext context) {
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Container(
          width: 40,
          height: 40,
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: AppColors.accentSoft,
            borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
            border: Border.all(color: AppColors.accent, width: 2),
          ),
          child: const Icon(
            Icons.language_outlined,
            color: AppColors.accentText,
            size: 20,
          ),
        ),
        const SizedBox(width: 13),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Text(
                entry.domain.isEmpty ? 'Unknown website' : entry.domain,
                style: const TextStyle(
                  color: AppColors.text,
                  fontSize: 14,
                  fontWeight: FontWeight.w700,
                ),
              ),
              const SizedBox(height: 4),
              Text(
                'First seen ${formatDate(entry.firstSeen)} · Last activity ${formatDate(entry.lastActivity)}',
                style: const TextStyle(color: AppColors.muted, fontSize: 12.5, height: 1.4),
              ),
            ],
          ),
        ),
        const SizedBox(width: 10),
        Column(
          crossAxisAlignment: CrossAxisAlignment.end,
          children: <Widget>[
            Text(
              '${entry.runs} runs',
              style: const TextStyle(color: AppColors.muted, fontSize: 12.5, fontWeight: FontWeight.w600),
            ),
            const SizedBox(height: 3),
            Text(
              '${entry.uploads} uploads',
              style: const TextStyle(color: AppColors.muted, fontSize: 12.5, fontWeight: FontWeight.w600),
            ),
          ],
        ),
      ],
    );
  }
}

class _ActivityRow extends StatelessWidget {
  const _ActivityRow({required this.entry});

  final ActivityEntry entry;

  @override
  Widget build(BuildContext context) {
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Container(
          width: 40,
          height: 40,
          alignment: Alignment.center,
          decoration: BoxDecoration(
            color: AppColors.surfaceSoft,
            borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
            border: Border.all(color: AppColors.border, width: 2),
          ),
          child: Icon(
            iconForKind(entry.kind),
            color: AppColors.muted,
            size: 20,
          ),
        ),
        const SizedBox(width: 13),
        Expanded(
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Text(
                plainKindLabel(entry.kind),
                style: const TextStyle(
                  color: AppColors.text,
                  fontSize: 14,
                  fontWeight: FontWeight.w700,
                ),
              ),
              if (entry.detail.isNotEmpty) ...<Widget>[
                const SizedBox(height: 4),
                Text(
                  entry.detail,
                  style: const TextStyle(color: AppColors.muted, fontSize: 13, height: 1.45),
                ),
              ],
              const SizedBox(height: 4),
              Text(
                formatTimestamp(entry.at),
                style: const TextStyle(color: AppColors.faint, fontSize: 12),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
