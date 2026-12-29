// Run detail: one run, its findings as the server's grouped claims
// in collapsible category modules (the raw findings, by category or
// by lens, for runs recorded before grouping landed), the consensus
// shape of the panel, and report exports.
//
// Progress uses polling, not SSE: the app authenticates with a Bearer
// header, and the browser SSE primitive cannot send one, so while the run
// is active this screen refetches the run detail every 2 seconds and stops
// on its own when the run reaches a terminal state.
import 'dart:async';

import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

// ApiException comes from the auth gateway seam, not the API
// client: the client pulls in the browser session store, and
// importing it here would make this screen impossible to widget
// test off the web. The exception type is the same one the
// client itself uses.
import 'api/auth_gateway.dart';
import 'refresh/app_refresher.dart';
import 'runs_api.dart';
import 'theme/app_theme.dart';
import 'widgets/app_card.dart';
import 'widgets/app_popup.dart';
import 'widgets/pull_refresh.dart';
import 'widgets/stage_board.dart';
import 'widgets/status_chip.dart';

part 'runs_detail/header_widgets.dart';
part 'runs_detail/panels.dart';
part 'runs_detail/findings.dart';
part 'runs_detail/walk.dart';
part 'runs_detail/findings_list.dart';
part 'runs_detail/labels.dart';
part 'runs_detail/risk.dart';

class RunDetailScreen extends StatefulWidget {
  const RunDetailScreen({
    super.key,
    required this.apiClient,
    required this.runId,
    this.initialRun,
  });

  final RunsApiClient apiClient;
  final String runId;
  final RunRecord? initialRun;

  @override
  State<RunDetailScreen> createState() => _RunDetailScreenState();
}

// Opens one run's detail as a layer over whatever is on screen
// (the window law, Critic 6 record 49): a window holding the
// detail screen, closed by the detail header's own close
// button. Never a pushed full page, so the tile index stays
// the base underneath and closing the layer returns to it.
Future<void> showRunDetailLayer(
  BuildContext context, {
  required RunsApiClient apiClient,
  required String runId,
  RunRecord? initialRun,
}) {
  return showDialog<void>(
    context: context,
    builder: (BuildContext dialogContext) {
      final Size size = MediaQuery.sizeOf(dialogContext);
      return Dialog(
        backgroundColor: AppColors.background,
        insetPadding: const EdgeInsets.symmetric(horizontal: 16, vertical: 24),
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1120),
          child: SizedBox(
            width: 1120,
            height: size.height * 0.88,
            child: RunDetailScreen(
              apiClient: apiClient,
              runId: runId,
              initialRun: initialRun,
            ),
          ),
        ),
      );
    },
  );
}

class _RunDetailScreenState extends State<RunDetailScreen> {
  RunDetail? _detail;
  bool _loading = true;
  // The last explicit load failed; the failure itself pops up in
  // a box, and this flag drives the standing retry row when no run
  // is on screen. Quiet polls never set it and never pop.
  bool _loadFailed = false;
  String? _exportingFormat;
  Timer? _pollTimer;
  Timer? _clockTimer;
  DateTime _now = DateTime.now();

  RunRecord? get _run => _detail?.run ?? widget.initialRun;
  List<RunFinding> get _findings =>
      _detail?.findings ?? const <RunFinding>[];
  List<FindingGroup> get _groups =>
      _detail?.groups ?? const <FindingGroup>[];

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _pollTimer?.cancel();
    _clockTimer?.cancel();
    super.dispose();
  }

  Future<void> _load({bool showLoading = true}) async {
    if (showLoading && mounted) {
      setState(() => _loading = true);
    }
    try {
      final RunDetail detail = await widget.apiClient.getRun(widget.runId);
      if (mounted) {
        setState(() {
          _detail = detail;
          _loadFailed = false;
        });
      }
    } on ApiException catch (error) {
      if (mounted && showLoading) {
        setState(() => _loadFailed = true);
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted && showLoading) {
        setState(() => _loadFailed = true);
        showErrorPopup(context, 'The run could not be loaded.');
      }
    } finally {
      if (mounted) {
        setState(() => _loading = false);
        _syncPolling();
      }
    }
  }

  void _syncPolling() {
    final RunRecord? run = _run;
    final bool active = run != null && runStatusIsActive(run.status);
    if (active && _pollTimer == null) {
      _pollTimer = Timer.periodic(const Duration(seconds: 2), (_) {
        _load(showLoading: false);
      });
    } else if (!active) {
      _pollTimer?.cancel();
      _pollTimer = null;
    }
    if (active && _clockTimer == null) {
      _clockTimer = Timer.periodic(const Duration(seconds: 1), (_) {
        if (mounted) {
          setState(() => _now = DateTime.now());
        }
      });
    } else if (!active) {
      _clockTimer?.cancel();
      _clockTimer = null;
    }
  }

  Future<void> _export(String format) async {
    final RunRecord? run = _run;
    if (run == null || _exportingFormat != null) {
      return;
    }
    setState(() => _exportingFormat = format);
    try {
      await downloadRunExport(widget.apiClient, run, format);
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Report exported as ${format.toUpperCase()}.'),
          ),
        );
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        showErrorPopup(context, 'The report was not exported.');
      }
    } finally {
      if (mounted) {
        setState(() => _exportingFormat = null);
      }
    }
  }

  // The pull reloads the run quietly (polling keeps doing its own
  // faster refresh while the run is active), then runs the app
  // update check.
  Future<void> _handlePullRefresh() {
    return AppRefresher.refreshDataThenCheck(
      () => _load(showLoading: false),
    );
  }

  @override
  Widget build(BuildContext context) {
    final RunRecord? currentRun = _run;
    final bool canExport = currentRun != null &&
        !runStatusBlockedByKey(currentRun.status) &&
        !runStatusIsActive(currentRun.status) &&
        _detail != null;
    return Scaffold(
      body: SafeArea(
        child: Column(
          children: <Widget>[
            _DetailHeader(
              onRefresh: _loading ? null : () => _load(),
              canExport: canExport,
              exportingFormat: _exportingFormat,
              onExport: _export,
            ),
            if (currentRun != null)
              _TopProgressBar(run: currentRun, now: _now),
            Expanded(
              child: PullRefresh(
                onRefresh: _handlePullRefresh,
                child: SingleChildScrollView(
                  physics: const AlwaysScrollableScrollPhysics(),
                  padding: EdgeInsets.fromLTRB(MediaQuery.sizeOf(context).width < 700 ? 14 : 20, MediaQuery.sizeOf(context).width < 700 ? 16 : 24, MediaQuery.sizeOf(context).width < 700 ? 14 : 20, MediaQuery.sizeOf(context).width < 700 ? 28 : 36),
                  child: Center(
                    child: ConstrainedBox(
                      constraints: const BoxConstraints(maxWidth: 1040),
                      child: _buildBody(),
                    ),
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildBody() {
    final RunRecord? run = _run;
    if (run == null) {
      if (_loading) {
        return _loadingCard('Loading run...');
      }
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          if (_loadFailed)
            const Text(
              'The run could not be loaded.',
              style: TextStyle(color: AppColors.muted, fontSize: 14),
            ),
          const SizedBox(height: 16),
          OutlinedButton.icon(
            onPressed: () => _load(),
            icon: const Icon(Icons.refresh, size: 18),
            label: const Text('Retry'),
          ),
        ],
      );
    }

    final bool blocked = runStatusBlockedByKey(run.status);
    final bool active = runStatusIsActive(run.status);
    final bool failed = runStatusIsFailed(run.status);
    final bool done = runStatusIsCompleted(run.status);
    final bool categorized =
        _findings.any((RunFinding f) => f.category.trim().isNotEmpty);
    final String rulebookHash = run.rulebookHash.trim();

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        _RunHeaderCard(run: run, now: _now),
        if (blocked) ...<Widget>[
          const SizedBox(height: 16),
          const _BlockedPanel(),
        ] else if (active) ...<Widget>[
          const SizedBox(height: 16),
          _CollapsibleStageBoard(run: run),
          const SizedBox(height: 16),
          _ProgressPanel(run: run),
        ] else if (failed) ...<Widget>[
          // A failed run always shows its failure state, even
          // when it holds partial findings (Critic 6 record 48):
          // the findings sections render below as usual, but the
          // failure panel is never gated on findings being empty.
          const SizedBox(height: 16),
          _CollapsibleStageBoard(run: run),
          const SizedBox(height: 16),
          _FailedPanel(run: run, onRetry: () => _load()),
        ],
        if (_loading && _detail == null && !blocked) ...<Widget>[
          const SizedBox(height: 16),
          _loadingCard('Loading findings...'),
        ],
        if (_findings.isNotEmpty || _groups.isNotEmpty) ...<Widget>[
          const SizedBox(height: 20),
          if ((categorized || _groups.isNotEmpty) &&
              rulebookHash.isNotEmpty) ...<Widget>[
            _RulebookStamp(hash: rulebookHash),
            const SizedBox(height: 12),
          ],
          if (_groups.isNotEmpty)
            _GroupedConsensusCard(groups: _groups)
          else
            _ConsensusCard(findings: _findings),
          if (!active) ...<Widget>[
            const SizedBox(height: 16),
            _CollapsibleStageBoard(run: run),
            if (!blocked && run.critics.isNotEmpty) ...<Widget>[
              const SizedBox(height: 16),
              _CriticSummaryCard(run: run),
            ],
          ],
          const SizedBox(height: 20),
          if (_groups.isNotEmpty)
            _GroupedFindings(groups: _groups)
          else if (categorized)
            _FindingsByCategory(findings: _findings)
          else
            _FindingsByLens(findings: _findings),
          const SizedBox(height: 20),
          _LiveWalkSection(
            apiClient: widget.apiClient,
            runId: run.id,
            autoCollapse: done,
          ),
        ] else if (!blocked && !active && !failed && _detail != null) ...<Widget>[
          const SizedBox(height: 16),
          _CollapsibleStageBoard(run: run),
          if (run.critics.isNotEmpty) ...<Widget>[
            const SizedBox(height: 16),
            _CriticSummaryCard(run: run),
          ],
          const SizedBox(height: 20),
          _LiveWalkSection(
            apiClient: widget.apiClient,
            runId: run.id,
            autoCollapse: done,
          ),
          AppCard(
            color: AppColors.surfaceRaised,
            padding: const EdgeInsets.symmetric(horizontal: 26, vertical: 30),
            child: Column(
              children: <Widget>[
                const Icon(
                  Icons.fact_check_outlined,
                  color: AppColors.accent,
                  size: 32,
                ),
                const SizedBox(height: 14),
                Text(
                  'No findings recorded',
                  style: Theme.of(context).textTheme.titleLarge,
                ),
                const SizedBox(height: 8),
                const Text(
                  'The panel finished this run without recording findings. Export the report for the full record.',
                  textAlign: TextAlign.center,
                  style: TextStyle(
                    color: AppColors.muted,
                    fontSize: 14,
                    height: 1.5,
                  ),
                ),
              ],
            ),
          ),
        ],
        if (run.riskLane != null) ...<Widget>[
          const SizedBox(height: 20),
          _RiskLaneCard(riskLane: run.riskLane!),
        ],
        if (_detail?.diff != null) ...<Widget>[
          const SizedBox(height: 20),
          _RegressionDiffCard(diff: _detail!.diff!),
        ],
        if (run.diagram.trim().isNotEmpty) ...<Widget>[
          const SizedBox(height: 20),
          _RelationshipDiagramCard(diagram: run.diagram),
        ],
        if (widget.apiClient.isOwnerOrAdmin) ...<Widget>[
          const SizedBox(height: 20),
          _OwnerLogsCard(
            apiClient: widget.apiClient,
            runId: run.id,
            runActive: active,
          ),
        ],
      ],
    );
  }

  Widget _loadingCard(String label) {
    return AppCard(
      padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 30),
      child: Row(
        children: <Widget>[
          const SizedBox(
            width: 22,
            height: 22,
            child: CircularProgressIndicator(strokeWidth: 2.4),
          ),
          const SizedBox(width: 14),
          Text(
            label,
            style: const TextStyle(color: AppColors.muted, fontSize: 14),
          ),
        ],
      ),
    );
  }
}
