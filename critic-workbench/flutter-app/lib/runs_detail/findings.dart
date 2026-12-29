// Run detail findings: part of the run detail library
// (modularity lane, Lane 8, Critic 8, record 65).
part of '../runs_detail.dart';

// Consensus, computed only from what the server returned: how many
// findings, how they spread across severities, and which claims more than
// one finding converged on.
class _ConsensusCard extends StatelessWidget {
  const _ConsensusCard({required this.findings});

  final List<RunFinding> findings;

  @override
  Widget build(BuildContext context) {
    final Map<String, int> bySeverity = <String, int>{};
    final Map<String, int> byClaim = <String, int>{};
    for (final RunFinding finding in findings) {
      final String severity =
          finding.severity.trim().isEmpty ? 'Unspecified' : finding.severity.trim();
      bySeverity[severity] = (bySeverity[severity] ?? 0) + 1;
      final String claim = finding.claim.trim().toLowerCase();
      if (claim.isNotEmpty) {
        byClaim[claim] = (byClaim[claim] ?? 0) + 1;
      }
    }
    final List<String> severities = bySeverity.keys.toList()
      ..sort((String a, String b) => severityRank(b).compareTo(severityRank(a)));
    final int agreedClaims =
        byClaim.values.where((int count) => count > 1).length;

    return AppCard(
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.groups_outlined,
                color: AppColors.accent2,
                size: 22,
              ),
              const SizedBox(width: 10),
              Text(
                'Panel consensus',
                style: Theme.of(context).textTheme.titleLarge,
              ),
            ],
          ),
          const SizedBox(height: 8),
          Text(
            '${findings.length} findings across ${byClaim.length} distinct claims. '
            '$agreedClaims ${agreedClaims == 1 ? 'claim was' : 'claims were'} raised by more than one finding, which is where the panel agrees most strongly.',
            style: Theme.of(context).textTheme.bodyMedium,
          ),
          const SizedBox(height: 16),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              for (final String severity in severities)
                StatusChip(
                  label: '$severity: ${bySeverity[severity]}',
                  color: severityColor(severity),
                  backgroundColor: severitySoftColor(severity),
                ),
            ],
          ),
        ],
      ),
    );
  }
}

// Consensus over the server's grouped findings: how many claims
// survived grouping, how many of them more than one critic raised,
// and how the claims spread across severities. Counts use the
// case-normalized severity keys from summarizeGroups, so a legacy
// "High" and a server "high" land on the same chip.
class _GroupedConsensusCard extends StatelessWidget {
  const _GroupedConsensusCard({required this.groups});

  final List<FindingGroup> groups;

  @override
  Widget build(BuildContext context) {
    final GroupConsensus consensus = summarizeGroups(groups);
    final List<String> severities = consensus.severityCounts.keys.toList()
      ..sort((String a, String b) =>
          severityRank(b).compareTo(severityRank(a)));
    return AppCard(
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.groups_outlined,
                color: AppColors.accent2,
                size: 22,
              ),
              const SizedBox(width: 10),
              Text(
                'Panel consensus',
                style: Theme.of(context).textTheme.titleLarge,
              ),
            ],
          ),
          const SizedBox(height: 8),
          Text(
            '${consensus.totalClaims} '
            '${consensus.totalClaims == 1 ? 'claim' : 'claims'} after grouping. '
            '${consensus.agreedClaims} raised by more than one critic, which is where the panel agrees most strongly.',
            style: Theme.of(context).textTheme.bodyMedium,
          ),
          const SizedBox(height: 16),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              for (final String severity in severities)
                StatusChip(
                  label:
                      '${titleCaseWord(severity)}: ${consensus.severityCounts[severity]}',
                  color: severityColor(severity),
                  backgroundColor: severitySoftColor(severity),
                ),
            ],
          ),
        ],
      ),
    );
  }
}

// The grouped report: one collapsible module per category, in the
// fixed category order, with categories outside the known set
// after them alphabetically and uncategorized groups last under
// Other. Modules holding the worst severity present start open;
// the rest start closed so a phone screen reads as a short list
// of headlines first. Below 900px the modules stack in one
// column; at 900px and up they alternate into two columns.
class _GroupedFindings extends StatefulWidget {
  const _GroupedFindings({required this.groups});

  final List<FindingGroup> groups;

  @override
  State<_GroupedFindings> createState() => _GroupedFindingsState();
}

class _GroupedFindingsState extends State<_GroupedFindings> {
  String _severityFilter = 'all';
  bool? _expandOverride;
  int _overrideVersion = 0;

  @override
  Widget build(BuildContext context) {
    final Map<String, int> sevCounts = <String, int>{};
    for (final FindingGroup group in widget.groups) {
      final String s =
          group.severityKey.isEmpty ? 'unspecified' : group.severityKey;
      sevCounts[s] = (sevCounts[s] ?? 0) + 1;
    }
    final List<FindingGroup> filtered = _severityFilter == 'all'
        ? widget.groups
        : widget.groups
            .where((FindingGroup g) =>
                (g.severityKey.isEmpty ? 'unspecified' : g.severityKey) ==
                _severityFilter)
            .toList(growable: false);

    final Map<String, List<FindingGroup>> byCategory =
        <String, List<FindingGroup>>{};
    for (final FindingGroup group in filtered) {
      final String category = group.category.trim().toLowerCase();
      byCategory.putIfAbsent(category, () => <FindingGroup>[]).add(group);
    }
    final List<String> unknown = byCategory.keys
        .where((String category) =>
            category.isNotEmpty &&
            !findingCategoryOrder.contains(category))
        .toList()
      ..sort();
    final List<String> ordered = <String>[
      for (final String category in findingCategoryOrder)
        if (byCategory.containsKey(category)) category,
      ...unknown,
      if (byCategory.containsKey('')) '',
    ];
    final List<Widget> modules = <Widget>[
      for (final String category in ordered)
        _CategoryModule(
          key: ValueKey<String>(
              'category-$category-$_severityFilter-$_overrideVersion'),
          displayName:
              category.isEmpty ? 'Other' : prettyCategoryName(category),
          groups: _GroupedFindingsHelpers._sortedGroups(byCategory[category]!),
          initiallyExpanded: _expandOverride ?? false,
        ),
    ];

    final List<String> filterOrder = <String>[
      'all',
      for (final String s in const <String>['critical', 'high', 'medium', 'low'])
        if ((sevCounts[s] ?? 0) > 0) s,
    ];

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Wrap(
          spacing: 8,
          runSpacing: 8,
          crossAxisAlignment: WrapCrossAlignment.center,
          children: <Widget>[
            for (final String key in filterOrder)
              ChoiceChip(
                label: Text(
                  key == 'all'
                      ? 'All (${widget.groups.length})'
                      : '${titleCaseWord(key)} (${sevCounts[key]})',
                ),
                selected: _severityFilter == key,
                onSelected: (_) => setState(() {
                  _severityFilter = key;
                  _expandOverride = null;
                  _overrideVersion++;
                }),
              ),
            TextButton(
              onPressed: () => setState(() {
                _expandOverride = true;
                _overrideVersion++;
              }),
              child: const Text('Expand all'),
            ),
            TextButton(
              onPressed: () => setState(() {
                _expandOverride = false;
                _overrideVersion++;
              }),
              child: const Text('Collapse all'),
            ),
          ],
        ),
        const SizedBox(height: 16),
        LayoutBuilder(
          builder: (BuildContext context, BoxConstraints constraints) {
            if (constraints.maxWidth < 900) {
              return Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: _GroupedFindingsHelpers._spaced(modules),
              );
            }
            final List<Widget> left = <Widget>[];
            final List<Widget> right = <Widget>[];
            for (int i = 0; i < modules.length; i++) {
              (i.isEven ? left : right).add(modules[i]);
            }
            return Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: _GroupedFindingsHelpers._spaced(left),
                  ),
                ),
                const SizedBox(width: 20),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: _GroupedFindingsHelpers._spaced(right),
                  ),
                ),
              ],
            );
          },
        ),
      ],
    );
  }
}

class _GroupedFindingsHelpers {
  static List<FindingGroup> _sortedGroups(List<FindingGroup> input) {
    return List<FindingGroup>.of(input)
      ..sort((FindingGroup a, FindingGroup b) {
        final int bySeverity =
            severityRank(b.severityKey).compareTo(severityRank(a.severityKey));
        if (bySeverity != 0) {
          return bySeverity;
        }
        return b.confidence.compareTo(a.confidence);
      });
  }

  static String _worstSeverity(List<FindingGroup> input) {
    String worst = '';
    int worstRank = -1;
    for (final FindingGroup group in input) {
      final int rank = severityRank(group.severityKey);
      if (rank > worstRank) {
        worstRank = rank;
        worst = group.severityKey;
      }
    }
    return worst;
  }

  static List<Widget> _spaced(List<Widget> children) {
    return <Widget>[
      for (int i = 0; i < children.length; i++) ...<Widget>[
        if (i > 0) const SizedBox(height: 20),
        children[i],
      ],
    ];
  }
}

// One category module: a card whose header names the category,
// counts its claims, and chips the worst severity inside. The
// body holds one card per grouped claim and collapses away so
// the report scans as headlines first.
class _CategoryModule extends StatefulWidget {
  const _CategoryModule({
    super.key,
    required this.displayName,
    required this.groups,
    required this.initiallyExpanded,
  });

  final String displayName;
  final List<FindingGroup> groups;
  final bool initiallyExpanded;

  @override
  State<_CategoryModule> createState() => _CategoryModuleState();
}

class _CategoryModuleState extends State<_CategoryModule> {
  late bool _expanded = widget.initiallyExpanded;

  @override
  Widget build(BuildContext context) {
    final String worst = _GroupedFindingsHelpers._worstSeverity(widget.groups);
    return AppCard(
      padding: const EdgeInsets.fromLTRB(20, 10, 20, 20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => setState(() => _expanded = !_expanded),
            child: Padding(
              padding: const EdgeInsets.symmetric(vertical: 10),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.center,
                children: <Widget>[
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        Text(
                          widget.displayName,
                          style: Theme.of(context).textTheme.titleMedium,
                        ),
                        const SizedBox(height: 3),
                        Text(
                          '${widget.groups.length} '
                          '${widget.groups.length == 1 ? 'claim' : 'claims'}',
                          style: const TextStyle(
                            color: AppColors.muted,
                            fontSize: 12.5,
                            fontWeight: FontWeight.w600,
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(width: 10),
                  StatusChip(
                    label: titleCaseWord(worst),
                    color: severityColor(worst),
                    backgroundColor: severitySoftColor(worst),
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
            const SizedBox(height: 6),
            for (int i = 0; i < widget.groups.length; i++) ...<Widget>[
              if (i > 0) const SizedBox(height: 12),
              _GroupCard(group: widget.groups[i]),
            ],
          ],
        ],
      ),
    );
  }
}

// One grouped claim: the headline in full, the facts as chips
// (severity, how many of the five critics raised it, confidence,
// the checklist item when cited), where it points, and the
// evidence behind a toggle so the card stays short until asked.
class _GroupCard extends StatefulWidget {
  const _GroupCard({required this.group});

  final FindingGroup group;

  @override
  State<_GroupCard> createState() => _GroupCardState();
}

class _GroupCardState extends State<_GroupCard> {
  bool _showEvidence = false;

  @override
  Widget build(BuildContext context) {
    final FindingGroup group = widget.group;
    final String severity =
        group.severityKey.isEmpty ? 'unspecified' : group.severityKey;
    final String location = cleanLocationLabel(group.location);
    final EvidencePresentation ev = buildEvidencePresentation(
      evidence: group.evidence,
      rawEvidence: group.rawEvidence,
      rawLocation: group.location,
    );
    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            cleanMainUiText(group.claim),
            style: Theme.of(context).textTheme.titleMedium,
          ),
          const SizedBox(height: 12),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              StatusChip(
                label: titleCaseWord(severity),
                color: severityColor(severity),
                backgroundColor: severitySoftColor(severity),
                icon: Icons.flag_outlined,
              ),
              StatusChip(
                label: criticsLabel(group.critics),
                color: AppColors.accent2Text,
                backgroundColor: AppColors.accent2Soft,
                icon: Icons.groups_outlined,
              ),
              StatusChip(
                label:
                    'Confidence ${group.confidence.clamp(0, 10)}/10',
                color: AppColors.muted,
                backgroundColor: AppColors.surfaceSoft,
              ),
              if (group.checklistId.trim().isNotEmpty)
                StatusChip(
                  label: group.checklistId.trim(),
                  color: AppColors.accent2Text,
                  backgroundColor: AppColors.accent2Soft,
                  icon: Icons.checklist_outlined,
                ),
            ],
          ),
          if (location.isNotEmpty) ...<Widget>[
            const SizedBox(height: 10),
            Text(
              'Where: $location',
              style: const TextStyle(
                color: AppColors.muted,
                fontSize: 12.5,
                height: 1.4,
              ),
            ),
          ],
          if (group.instances > group.critics) ...<Widget>[
            const SizedBox(height: 6),
            Text(
              'Raised ${group.instances} times in total',
              style: const TextStyle(
                color: AppColors.muted,
                fontSize: 12.5,
                height: 1.4,
              ),
            ),
          ],
          if (ev.hasAny) ...<Widget>[
            const SizedBox(height: 10),
            GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTap: () => setState(() => _showEvidence = !_showEvidence),
              child: Padding(
                padding: const EdgeInsets.symmetric(vertical: 4),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: <Widget>[
                    Icon(
                      _showEvidence
                          ? Icons.expand_less
                          : Icons.expand_more,
                      color: AppColors.accent2Text,
                      size: 18,
                    ),
                    const SizedBox(width: 4),
                    Text(
                      _showEvidence ? 'Hide evidence' : 'Show evidence',
                      style: const TextStyle(
                        color: AppColors.accent2Text,
                        fontSize: 13,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                  ],
                ),
              ),
            ),
            if (_showEvidence) ...<Widget>[
              const SizedBox(height: 6),
              _EvidenceDetailsBlock(presentation: ev),
            ],
          ],
        ],
      ),
    );
  }
}

class _EvidenceDetailsBlock extends StatelessWidget {
  const _EvidenceDetailsBlock({required this.presentation});

  final EvidencePresentation presentation;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        if (presentation.plainText.isNotEmpty) ...<Widget>[
          const Text(
            'EVIDENCE',
            style: TextStyle(
              color: AppColors.muted,
              fontSize: 11,
              fontWeight: FontWeight.w700,
              letterSpacing: 0.7,
            ),
          ),
          const SizedBox(height: 4),
          SelectableText(
            presentation.plainText,
            style: const TextStyle(
              color: AppColors.muted,
              fontSize: 14,
              height: 1.55,
            ),
          ),
        ],
        if (presentation.proofCode.isNotEmpty) ...<Widget>[
          if (presentation.plainText.isNotEmpty) const SizedBox(height: 12),
          Row(
            children: <Widget>[
              const Text(
                'PROOF CODE',
                style: TextStyle(
                  color: AppColors.muted,
                  fontSize: 11,
                  fontWeight: FontWeight.w700,
                  letterSpacing: 0.7,
                ),
              ),
              const Spacer(),
              TextButton.icon(
                onPressed: () {
                  Clipboard.setData(
                      ClipboardData(text: presentation.proofCode));
                  ScaffoldMessenger.of(context).showSnackBar(
                    const SnackBar(content: Text('Proof code copied.')),
                  );
                },
                style: TextButton.styleFrom(
                  padding:
                      const EdgeInsets.symmetric(horizontal: 8, vertical: 2),
                  minimumSize: Size.zero,
                  tapTargetSize: MaterialTapTargetSize.shrinkWrap,
                ),
                icon: const Icon(Icons.copy_outlined, size: 14),
                label: const Text('Copy', style: TextStyle(fontSize: 12)),
              ),
            ],
          ),
          const SizedBox(height: 6),
          Container(
            width: double.infinity,
            padding: const EdgeInsets.all(12),
            decoration: BoxDecoration(
              color: AppColors.background,
              borderRadius: BorderRadius.circular(10),
              border: Border.all(color: AppColors.border),
            ),
            child: SelectableText(
              presentation.proofCode,
              style: const TextStyle(
                fontFamily: 'monospace',
                fontSize: 12.5,
                height: 1.45,
                color: AppColors.text,
              ),
            ),
          ),
        ],
      ],
    );
  }
}

// The rulebook stamp: which Critic rulebook bundle, by hash, the
// panel judged this run against. Shown at the top of the report for
// categorized runs whose record carries the hash.
class _RulebookStamp extends StatelessWidget {
  const _RulebookStamp({required this.hash});

  final String hash;

  @override
  Widget build(BuildContext context) {
    final String short = hash.length <= 8 ? hash : hash.substring(0, 8);
    return Row(
      children: <Widget>[
        const Icon(
          Icons.menu_book_outlined,
          color: AppColors.faint,
          size: 16,
        ),
        const SizedBox(width: 8),
        Expanded(
          child: Text(
            'Judged against Critic rulebook $short',
            style: const TextStyle(
              color: AppColors.faint,
              fontSize: 12.5,
              fontWeight: FontWeight.w600,
              letterSpacing: 0.3,
            ),
          ),
        ),
      ],
    );
  }
}
