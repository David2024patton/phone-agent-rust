// The review queue screen (TODO T-H.23): one cross-repo
// list of everything awaiting review, ranked by the server
// by what each change needs and what it is worth. The
// screen owns loading, errors, and the card actions; the
// board and card widgets stay platform-free.
//
// Actions route work, they never do GitHub work from here:
// Start review and Re-check call the server's validated
// diff run creation path through the queue endpoints, Open
// run reuses the runs surface's detail screen, and Mark
// seen stamps the run the owner is looking at. Merging,
// closing, and commenting stay on GitHub, where the posted
// review already lives.

import 'package:flutter/material.dart';

import '../../api/api_client.dart';
import '../../queue_api.dart';
import '../../runs_api.dart';
import '../../runs_detail.dart';
import '../../theme/app_theme.dart';
import '../../widgets/app_card.dart';
import '../../widgets/app_popup.dart';
import '../../widgets/pull_refresh.dart';
import '../../widgets/queue_board.dart';
import '../../widgets/section_heading.dart';

class QueueScreen extends StatefulWidget {
  const QueueScreen({
    super.key,
    this.apiClient,
    this.runsApiClient,
    this.onOpenRun,
  });

  /// Tests and the shell inject clients; when omitted, the
  /// screen builds its own against the app session.
  final QueueApiClient? apiClient;
  final RunsApiClient? runsApiClient;

  /// When set, opening a run reports through this callback
  /// (the shell uses it for hash routing) instead of pushing
  /// the detail screen directly.
  final void Function(String runId)? onOpenRun;

  @override
  State<QueueScreen> createState() => _QueueScreenState();
}

class _QueueScreenState extends State<QueueScreen> {
  late final QueueApiClient _queueClient =
      widget.apiClient ?? QueueApiClient();
  late final RunsApiClient _runsClient = widget.runsApiClient ??
      RunsApiClient(tokenStore: _queueClient.tokenStore);

  QueueSnapshot? _snapshot;
  bool _loading = true;
  String _busyPendingId = '';

  @override
  void initState() {
    super.initState();
    _load();
  }

  // Every load on this screen is user-driven (first load, the
  // refresh button, a pull, or the reload after an action), so a
  // failure pops up in a box instead of landing as an inline line.
  Future<void> _load({bool showLoading = true}) async {
    if (showLoading) {
      setState(() => _loading = true);
    }
    try {
      final snapshot = await _queueClient.fetchQueue();
      if (!mounted) return;
      setState(() {
        _snapshot = snapshot;
        _loading = false;
      });
    } on ApiException catch (error) {
      if (!mounted) return;
      setState(() => _loading = false);
      showErrorPopup(context, error.message);
    }
  }

  Future<void> _start(QueueItem item) async {
    setState(() => _busyPendingId = item.pendingId);
    try {
      final run = await _queueClient.startReview(item.pendingId);
      if (!mounted) return;
      setState(() => _busyPendingId = '');
      await _load(showLoading: false);
      if (!mounted) return;
      _openRun(run.id);
    } on ApiException catch (error) {
      if (!mounted) return;
      setState(() => _busyPendingId = '');
      showErrorPopup(context, error.message);
    }
  }

  Future<void> _seen(QueueItem item) async {
    try {
      await _queueClient.markSeen(item.runId);
      if (!mounted) return;
      await _load(showLoading: false);
    } on ApiException catch (error) {
      if (!mounted) return;
      showErrorPopup(context, error.message);
    }
  }

  void _openRun(String runId) {
    if (runId.isEmpty) return;
    if (widget.onOpenRun != null) {
      widget.onOpenRun!(runId);
      return;
    }
    showRunDetailLayer(context, apiClient: _runsClient, runId: runId)
        .then((_) {
          if (mounted) {
            _load(showLoading: false);
          }
        });
  }

  @override
  Widget build(BuildContext context) {
    final bool phone = MediaQuery.sizeOf(context).width < 700;
    return PullRefresh(
      onRefresh: () => _load(showLoading: false),
      child: SingleChildScrollView(
        physics: const AlwaysScrollableScrollPhysics(),
        padding: EdgeInsets.fromLTRB(
          phone ? 14 : 20,
          phone ? 16 : 24,
          phone ? 14 : 20,
          phone ? 28 : 36,
        ),
        child: Center(
          child: ConstrainedBox(
            constraints: const BoxConstraints(maxWidth: 1040),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    const Expanded(
                      child: SectionHeading(
                        eyebrow: 'Triage',
                        title: 'Review queue',
                        body: 'Every pull request waiting on a review across your connected repositories, in the order it deserves attention.',
                      ),
                    ),
                    IconButton(
                      onPressed: _loading ? null : () => _load(),
                      tooltip: 'Refresh queue',
                      icon: const Icon(Icons.refresh),
                    ),
                  ],
                ),
                SizedBox(height: phone ? 16 : 24),
                _body(),
              ],
            ),
          ),
        ),
      ),
    );
  }

  Widget _body() {
    if (_loading && _snapshot == null) {
      return const Padding(
        padding: EdgeInsets.symmetric(vertical: 48),
        child: Center(child: CircularProgressIndicator()),
      );
    }
    if (_snapshot == null) {
      // The load failure itself already popped up in a box; this
      // card is the standing state (nothing loaded yet) with the
      // way back in.
      return AppCard(
        color: AppColors.surfaceRaised,
        padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 34),
        child: Column(
          children: <Widget>[
            const Icon(
              Icons.cloud_off_outlined,
              color: AppColors.muted,
              size: 32,
            ),
            const SizedBox(height: 14),
            Text(
              'The review queue could not be loaded',
              style: Theme.of(context).textTheme.titleLarge,
            ),
            const SizedBox(height: 8),
            const Text(
              'Nothing is shown because the queue has not answered yet.',
              textAlign: TextAlign.center,
              style: TextStyle(
                color: AppColors.muted,
                fontSize: 14,
                height: 1.5,
              ),
            ),
            const SizedBox(height: 18),
            ElevatedButton.icon(
              onPressed: () => _load(),
              icon: const Icon(Icons.refresh, size: 18),
              label: const Text('Try again'),
            ),
          ],
        ),
      );
    }
    final snapshot = _snapshot!;
    return QueueBoard(
      items: snapshot.items,
      rule: snapshot.rule,
      now: DateTime.now(),
      busyPendingId: _busyPendingId,
      onStart: _start,
      onRecheck: _start,
      onOpenRun: (item) => _openRun(item.runId),
      onSeen: _seen,
    );
  }
}
