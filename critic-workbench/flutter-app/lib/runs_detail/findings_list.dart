// Run detail findings list: part of the run detail library
// (modularity lane, Lane 8, Critic 8, record 65).
part of '../runs_detail.dart';

class _FindingsByLens extends StatelessWidget {
  const _FindingsByLens({required this.findings});

  final List<RunFinding> findings;

  @override
  Widget build(BuildContext context) {
    final Map<String, List<RunFinding>> groups = <String, List<RunFinding>>{};
    for (final RunFinding finding in findings) {
      final String lens =
          finding.lens.trim().isEmpty ? 'General' : finding.lens.trim();
      groups.putIfAbsent(lens, () => <RunFinding>[]).add(finding);
    }
    final List<String> lenses = groups.keys.toList();

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        for (int i = 0; i < lenses.length; i++) ...<Widget>[
          if (i > 0) const SizedBox(height: 24),
          _FindingGroup(
            heading: prettyLensName(lenses[i]).toUpperCase(),
            findings: groups[lenses[i]]!,
          ),
        ],
      ],
    );
  }
}

// The category report: one section per category in the fixed category
// order, showing only categories that carry findings. Findings without
// a category never appear here; the caller switches the whole report
// to the lens grouping when a run has no categorized findings at all.
class _FindingsByCategory extends StatelessWidget {
  const _FindingsByCategory({required this.findings});

  final List<RunFinding> findings;

  @override
  Widget build(BuildContext context) {
    final Map<String, List<RunFinding>> groups = <String, List<RunFinding>>{};
    for (final RunFinding finding in findings) {
      final String category = finding.category.trim();
      if (category.isEmpty) {
        continue;
      }
      groups.putIfAbsent(category, () => <RunFinding>[]).add(finding);
    }
    final List<String> ordered = <String>[
      for (final String category in findingCategoryOrder)
        if (groups.containsKey(category)) category,
      // A category outside the known order still gets its section,
      // after the known ones, rather than dropping out of the report.
      for (final String category in groups.keys)
        if (!findingCategoryOrder.contains(category)) category,
    ];

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        for (int i = 0; i < ordered.length; i++) ...<Widget>[
          if (i > 0) const SizedBox(height: 24),
          _FindingGroup(
            heading: prettyCategoryName(ordered[i]).toUpperCase(),
            findings: groups[ordered[i]]!,
          ),
        ],
      ],
    );
  }
}

// One collapsible report section for legacy ungrouped runs: starts
// collapsed by default so cells stay compact until the user opens them.
class _FindingGroup extends StatefulWidget {
  const _FindingGroup({required this.heading, required this.findings});

  final String heading;
  final List<RunFinding> findings;

  @override
  State<_FindingGroup> createState() => _FindingGroupState();
}

class _FindingGroupState extends State<_FindingGroup> {
  bool _expanded = false;

  @override
  Widget build(BuildContext context) {
    final List<RunFinding> sorted = List<RunFinding>.of(widget.findings)
      ..sort((RunFinding a, RunFinding b) {
        final int bySeverity =
            severityRank(b.severity).compareTo(severityRank(a.severity));
        if (bySeverity != 0) {
          return bySeverity;
        }
        return b.confidence.compareTo(a.confidence);
      });
    return AppCard(
      padding: const EdgeInsets.fromLTRB(20, 10, 20, 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => setState(() => _expanded = !_expanded),
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 8),
              child: Row(
                children: <Widget>[
                  Expanded(
                    child: Text(
                      widget.heading,
                      style: const TextStyle(
                        color: AppColors.accentText,
                        fontSize: 12,
                        fontWeight: FontWeight.w700,
                        letterSpacing: 1.15,
                      ),
                    ),
                  ),
                  StatusChip(
                    label:
                        '${sorted.length} ${sorted.length == 1 ? 'finding' : 'findings'}',
                    color: AppColors.muted,
                    backgroundColor: AppColors.surfaceRaised,
                  ),
                  const SizedBox(width: 6),
                  Icon(
                    _expanded ? Icons.expand_less : Icons.expand_more,
                    color: AppColors.muted,
                    size: 22,
                  ),
                ],
              ),
            ),
          ),
          if (_expanded) ...<Widget>[
            const SizedBox(height: 8),
            for (int i = 0; i < sorted.length; i++) ...<Widget>[
              if (i > 0) const SizedBox(height: 12),
              _FindingCard(finding: sorted[i]),
            ],
          ],
        ],
      ),
    );
  }
}

class _FindingCard extends StatelessWidget {
  const _FindingCard({required this.finding});

  final RunFinding finding;

  @override
  Widget build(BuildContext context) {
    final String severity =
        finding.severity.trim().isEmpty ? 'Unspecified' : finding.severity.trim();
    final double confidence = finding.confidence.clamp(0, 10).toDouble();
    return AppCard(
      padding: const EdgeInsets.all(20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              StatusChip(
                label: severity,
                color: severityColor(severity),
                backgroundColor: severitySoftColor(severity),
                icon: Icons.flag_outlined,
              ),
              if (finding.checklistId.trim().isNotEmpty) ...<Widget>[
                const SizedBox(width: 8),
                StatusChip(
                  label: finding.checklistId.trim(),
                  color: AppColors.accent2Text,
                  backgroundColor: AppColors.accent2Soft,
                  icon: Icons.checklist_outlined,
                ),
              ],
              const SizedBox(width: 10),
              Expanded(
                child: Align(
                  alignment: Alignment.centerRight,
                  child: Text(
                    'Confidence ${formatConfidence(confidence)}/10',
                    style: const TextStyle(
                      color: AppColors.muted,
                      fontSize: 12.5,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 13),
          Text(
            finding.claim.isEmpty
                ? 'Untitled claim'
                : cleanMainUiText(finding.claim),
            style: Theme.of(context).textTheme.titleMedium,
          ),
          Builder(
            builder: (BuildContext context) {
              final EvidencePresentation ev = buildEvidencePresentation(
                evidence: finding.evidence,
                rawEvidence: finding.evidence,
                rawLocation: finding.location,
              );
              if (!ev.hasAny) {
                return const SizedBox.shrink();
              }
              return Padding(
                padding: const EdgeInsets.only(top: 8),
                child: _EvidenceDetailsBlock(presentation: ev),
              );
            },
          ),
          const SizedBox(height: 14),
          ClipRRect(
            borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
            child: LinearProgressIndicator(
              value: confidence / 10,
              minHeight: 8,
              backgroundColor: AppColors.surfaceSoft,
              color: AppColors.accent,
            ),
          ),
        ],
      ),
    );
  }
}
