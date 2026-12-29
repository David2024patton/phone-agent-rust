// Run detail risk: part of the run detail library
// (modularity lane, Lane 8, Critic 8, record 65).
part of '../runs_detail.dart';

class _RiskLaneCard extends StatefulWidget {
  const _RiskLaneCard({required this.riskLane});

  final RunRiskLane riskLane;

  @override
  State<_RiskLaneCard> createState() => _RiskLaneCardState();
}

class _RiskLaneCardState extends State<_RiskLaneCard> {
  bool _expanded = false;

  @override
  Widget build(BuildContext context) {
    final RunRiskLane rl = widget.riskLane;
    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.shield_outlined,
                color: AppColors.accent,
                size: 20,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      'Risk Lane',
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                    const SizedBox(height: 2),
                    Text(
                      'Score ${rl.score}/100 | Band: ${rl.band} | Lane: ${rl.lane}',
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 12,
                      ),
                    ),
                  ],
                ),
              ),
              if (rl.factors.isNotEmpty)
                TextButton.icon(
                  onPressed: () => setState(() => _expanded = !_expanded),
                  icon: Icon(
                    _expanded ? Icons.expand_less : Icons.expand_more,
                    size: 18,
                  ),
                  label: Text(_expanded ? 'Hide factors' : 'Show factors'),
                ),
            ],
          ),
          const SizedBox(height: 12),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              _DiffPill(label: 'Mode: ${rl.effectiveMode}'),
              if (rl.shadow)
                const _DiffPill(label: 'Shadow (approves nothing)'),
              if (rl.adversarialVerify)
                const _DiffPill(label: 'Adversarial verify'),
              if (rl.overridden)
                _DiffPill(label: 'Override: ${rl.overrideReason}'),
              for (final String s in rl.surfaces)
                _DiffPill(label: 'Surface: $s'),
            ],
          ),
          if (_expanded && rl.factors.isNotEmpty) ...<Widget>[
            const SizedBox(height: 12),
            Container(
              width: double.infinity,
              padding: const EdgeInsets.all(12),
              decoration: BoxDecoration(
                color: AppColors.background,
                borderRadius: BorderRadius.circular(10),
                border: Border.all(color: AppColors.border),
              ),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  for (final RunRiskFactor f in rl.factors)
                    Padding(
                      padding: const EdgeInsets.symmetric(vertical: 2),
                      child: Text(
                        '${f.name} (${f.weight >= 0 ? '+${f.weight}' : '${f.weight}'}): ${f.detail}',
                        style: const TextStyle(
                          color: AppColors.muted,
                          fontSize: 12,
                        ),
                      ),
                    ),
                ],
              ),
            ),
          ],
        ],
      ),
    );
  }
}

class _RegressionDiffCard extends StatefulWidget {
  const _RegressionDiffCard({required this.diff});

  final RunDiff diff;

  @override
  State<_RegressionDiffCard> createState() => _RegressionDiffCardState();
}

class _RegressionDiffCardState extends State<_RegressionDiffCard> {
  bool _expanded = false;

  @override
  Widget build(BuildContext context) {
    final RunDiff diff = widget.diff;
    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.compare_arrows_outlined,
                color: AppColors.accent,
                size: 20,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      'Regression Diff',
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                    const SizedBox(height: 2),
                    Text(
                      'Compared with ${diff.previousRunId}',
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 12,
                      ),
                    ),
                  ],
                ),
              ),
              TextButton.icon(
                onPressed: () => setState(() => _expanded = !_expanded),
                icon: Icon(
                  _expanded ? Icons.expand_less : Icons.expand_more,
                  size: 18,
                ),
                label: Text(_expanded ? 'Hide diff' : 'Show diff'),
              ),
            ],
          ),
          const SizedBox(height: 12),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              _DiffPill(label: '+${diff.newCount} New'),
              _DiffPill(label: '-${diff.fixedCount} Fixed'),
              _DiffPill(label: '${diff.openCount} Still Open'),
            ],
          ),
          if (_expanded) ...<Widget>[
            const SizedBox(height: 12),
            if (diff.newItems.isNotEmpty) ...<Widget>[
              _DiffSection(title: 'New', items: diff.newItems),
              const SizedBox(height: 10),
            ],
            if (diff.fixedItems.isNotEmpty) ...<Widget>[
              _DiffSection(title: 'Fixed', items: diff.fixedItems),
              const SizedBox(height: 10),
            ],
            if (diff.stillOpen.isNotEmpty)
              _DiffSection(title: 'Still Open', items: diff.stillOpen),
          ],
        ],
      ),
    );
  }
}

class _DiffPill extends StatelessWidget {
  const _DiffPill({required this.label});

  final String label;

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(
        color: AppColors.background,
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: AppColors.border),
      ),
      child: Text(
        label,
        style: const TextStyle(
          color: AppColors.text,
          fontSize: 12,
          fontWeight: FontWeight.w600,
        ),
      ),
    );
  }
}

class _DiffSection extends StatelessWidget {
  const _DiffSection({required this.title, required this.items});

  final String title;
  final List<RunDiffItem> items;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: AppColors.background,
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: AppColors.border),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            '$title (${items.length})',
            style: const TextStyle(
              color: AppColors.text,
              fontWeight: FontWeight.w600,
              fontSize: 13,
            ),
          ),
          const SizedBox(height: 6),
          for (final RunDiffItem item in items.take(15))
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 2),
              child: Builder(
                builder: (BuildContext context) {
                  final String cleanTitle = cleanMainUiText(item.title);
                  final String cleanFile = cleanLocationLabel(item.file);
                  return Text(
                    '[${item.severity}] $cleanTitle${cleanFile.isNotEmpty ? ' ($cleanFile)' : ''}',
                    style: const TextStyle(
                      color: AppColors.muted,
                      fontSize: 12,
                    ),
                  );
                },
              ),
            ),
        ],
      ),
    );
  }
}

class _RelationshipDiagramCard extends StatefulWidget {
  const _RelationshipDiagramCard({required this.diagram});

  final String diagram;

  @override
  State<_RelationshipDiagramCard> createState() =>
      _RelationshipDiagramCardState();
}

class _RelationshipDiagramCardState extends State<_RelationshipDiagramCard> {
  bool _expanded = false;

  @override
  Widget build(BuildContext context) {
    final String cleaned = widget.diagram
        .replaceFirst('===== RELATIONSHIP DIAGRAM =====', '')
        .trim();
    final List<String> lines = cleaned
        .split('\n')
        .where((String l) => l.trim().isNotEmpty)
        .toList(growable: false);
    final String summary = lines.firstWhere(
      (String l) => l.startsWith('Census:'),
      orElse: () => 'Module wiring and orphan-file census',
    );
    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.account_tree_outlined,
                color: AppColors.accent,
                size: 20,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      'Relationship Diagram',
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                    const SizedBox(height: 2),
                    Text(
                      summary,
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 12,
                      ),
                    ),
                  ],
                ),
              ),
              TextButton.icon(
                onPressed: () => setState(() => _expanded = !_expanded),
                icon: Icon(
                  _expanded ? Icons.expand_less : Icons.expand_more,
                  size: 18,
                ),
                label: Text(_expanded ? 'Hide graph' : 'Show graph'),
              ),
            ],
          ),
          if (_expanded) ...<Widget>[
            const SizedBox(height: 12),
            Container(
              width: double.infinity,
              constraints: const BoxConstraints(maxHeight: 360),
              padding: const EdgeInsets.all(12),
              decoration: BoxDecoration(
                color: AppColors.background,
                borderRadius: BorderRadius.circular(10),
                border: Border.all(color: AppColors.border),
              ),
              child: SingleChildScrollView(
                child: SelectableText(
                  cleaned,
                  style: const TextStyle(
                    fontFamily: 'monospace',
                    fontSize: 12,
                    height: 1.4,
                    color: AppColors.text,
                  ),
                ),
              ),
            ),
          ],
        ],
      ),
    );
  }
}

class _OwnerLogsCard extends StatefulWidget {
  const _OwnerLogsCard({
    required this.apiClient,
    required this.runId,
    required this.runActive,
  });

  final RunsApiClient apiClient;
  final String runId;
  final bool runActive;

  @override
  State<_OwnerLogsCard> createState() => _OwnerLogsCardState();
}

class _OwnerLogsCardState extends State<_OwnerLogsCard> {
  bool _expanded = false;
  bool _loading = false;
  bool _forbidden = false;
  // The last fetch failed; the failure itself pops up in a box
  // (except on the quiet auto-refetch below), and this flag
  // drives the standing note in the card.
  bool _loadFailed = false;
  RunLogsPayload? _payload;
  String _filter = 'all';

  Future<void> _fetchLogs({bool quiet = false}) async {
    if (_loading) {
      return;
    }
    setState(() {
      _loading = true;
      _loadFailed = false;
    });
    try {
      final RunLogsPayload payload =
          await widget.apiClient.getRunLogs(widget.runId);
      if (mounted) {
        setState(() {
          _payload = payload;
          _loading = false;
        });
      }
    } on ApiException catch (err) {
      if (mounted) {
        if (err.statusCode == 403 || err.statusCode == 401) {
          setState(() {
            _forbidden = true;
            _loading = false;
          });
        } else {
          setState(() {
            _loadFailed = true;
            _loading = false;
          });
          if (!quiet) {
            showErrorPopup(context, err.message);
          }
        }
      }
    } catch (_) {
      if (mounted) {
        setState(() {
          _loadFailed = true;
          _loading = false;
        });
        if (!quiet) {
          showErrorPopup(context, 'Logs could not be loaded.');
        }
      }
    }
  }

  @override
  void didUpdateWidget(covariant _OwnerLogsCard oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (_expanded && widget.runActive && !_loading) {
      _fetchLogs(quiet: true);
    }
  }

  List<RunLogEvent> _filteredEvents(List<RunLogEvent> events) {
    switch (_filter) {
      case 'warn_err':
        return events
            .where((RunLogEvent e) =>
                e.level == 'warn' ||
                e.level == 'error' ||
                e.kind == 'refusal')
            .toList(growable: false);
      case 'verdicts':
        return events
            .where((RunLogEvent e) => e.kind == 'verdict')
            .toList(growable: false);
      case 'speed':
        return events
            .where((RunLogEvent e) =>
                e.event.contains('speed') ||
                e.event.contains('gpu') ||
                e.event.contains('walk'))
            .toList(growable: false);
      default:
        return events;
    }
  }

  String _fmtTime(DateTime? t) {
    if (t == null) return '--:--:--';
    final DateTime local = t.toLocal();
    final String h = local.hour.toString().padLeft(2, '0');
    final String m = local.minute.toString().padLeft(2, '0');
    final String s = local.second.toString().padLeft(2, '0');
    return '$h:$m:$s';
  }

  @override
  Widget build(BuildContext context) {
    if (_forbidden) {
      return const SizedBox.shrink();
    }
    final RunLogsPayload? payload = _payload;
    final List<RunLogEvent> events =
        payload == null ? const <RunLogEvent>[] : _filteredEvents(payload.events);

    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(18),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () {
              final bool next = !_expanded;
              setState(() => _expanded = next);
              if (next && _payload == null) {
                _fetchLogs();
              }
            },
            child: Row(
              children: <Widget>[
                const Icon(
                  Icons.terminal_outlined,
                  color: AppColors.accent,
                  size: 20,
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Wrap(
                        spacing: 8,
                        runSpacing: 4,
                        crossAxisAlignment: WrapCrossAlignment.center,
                        children: <Widget>[
                          Text(
                            'Behind-the-scenes logs',
                            style: Theme.of(context).textTheme.titleMedium,
                          ),
                          const _DiffPill(label: 'Owner only'),
                        ],
                      ),
                      const SizedBox(height: 2),
                      Text(
                        payload == null
                            ? 'Pipeline events, local GPU timings, and diagnostics'
                            : '${payload.count} events (${payload.source})',
                        style: const TextStyle(
                          color: AppColors.muted,
                          fontSize: 12,
                        ),
                      ),
                    ],
                  ),
                ),
                TextButton.icon(
                  onPressed: () {
                    final bool next = !_expanded;
                    setState(() => _expanded = next);
                    if (next && _payload == null) {
                      _fetchLogs();
                    }
                  },
                  icon: Icon(
                    _expanded ? Icons.expand_less : Icons.expand_more,
                    size: 18,
                  ),
                  label: Text(_expanded ? 'Hide logs' : 'Show logs'),
                ),
              ],
            ),
          ),
          if (_expanded) ...<Widget>[
            const SizedBox(height: 12),
            Wrap(
              spacing: 8,
              runSpacing: 8,
              crossAxisAlignment: WrapCrossAlignment.center,
              children: <Widget>[
                for (final (String key, String label) in const <(String, String)>[
                  ('all', 'All'),
                  ('warn_err', 'Warn / Error'),
                  ('verdicts', 'Verdicts'),
                  ('speed', 'Speed & Walk'),
                ])
                  ChoiceChip(
                    label: Text(label),
                    selected: _filter == key,
                    onSelected: (_) => setState(() => _filter = key),
                  ),
                IconButton(
                  onPressed: _loading ? null : _fetchLogs,
                  tooltip: 'Refresh logs',
                  icon: _loading
                      ? const SizedBox(
                          width: 16,
                          height: 16,
                          child: CircularProgressIndicator(strokeWidth: 2),
                        )
                      : const Icon(Icons.refresh, size: 18),
                ),
              ],
            ),
            const SizedBox(height: 10),
            if (_loadFailed)
              const Padding(
                padding: EdgeInsets.symmetric(vertical: 12),
                child: Text(
                  'Logs could not be loaded. Use the refresh button to try again.',
                  style: TextStyle(color: AppColors.muted, fontSize: 12.5),
                ),
              )
            else if (_loading && payload == null)
              const Padding(
                padding: EdgeInsets.symmetric(vertical: 12),
                child: Text(
                  'Loading behind-the-scenes logs...',
                  style: TextStyle(color: AppColors.muted, fontSize: 12.5),
                ),
              )
            else if (events.isEmpty)
              const Padding(
                padding: EdgeInsets.symmetric(vertical: 12),
                child: Text(
                  'No matching diagnostic events recorded for this run.',
                  style: TextStyle(color: AppColors.muted, fontSize: 12.5),
                ),
              )
            else
              Container(
                width: double.infinity,
                constraints: const BoxConstraints(maxHeight: 380),
                padding: const EdgeInsets.all(12),
                decoration: BoxDecoration(
                  color: AppColors.background,
                  borderRadius: BorderRadius.circular(10),
                  border: Border.all(color: AppColors.border),
                ),
                child: SingleChildScrollView(
                  child: SelectableText(
                    events.map((RunLogEvent e) {
                      final String fields = e.fields.isEmpty
                          ? ''
                          : ' | ${e.fields.entries.map((MapEntry<String, String> kv) => '${kv.key}=${kv.value}').join(' ')}';
                      return '[${_fmtTime(e.time)}] [${e.level.toUpperCase()}] ${e.module}.${e.event}: ${e.message}$fields';
                    }).join('\n'),
                    style: const TextStyle(
                      fontFamily: 'monospace',
                      fontSize: 11.5,
                      height: 1.45,
                      color: AppColors.text,
                    ),
                  ),
                ),
              ),
          ],
        ],
      ),
    );
  }
}
