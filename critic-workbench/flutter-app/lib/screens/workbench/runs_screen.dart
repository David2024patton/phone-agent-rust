import 'dart:async';

import 'package:flutter/material.dart';

import '../../api/api_client.dart';
import '../../refresh/app_refresher.dart';
import '../../runs_api.dart';
import '../../runs_detail.dart';
import '../../theme/app_theme.dart';
import '../../widgets/app_card.dart';
import '../../widgets/app_input.dart';
import '../../widgets/app_popup.dart';
import '../../widgets/pull_refresh.dart';
import '../../widgets/diff_run_fields.dart';
import '../../widgets/section_heading.dart';
import '../../widgets/status_chip.dart';

// The Runs tab: start a panel run from a URL, a repository, or pasted
// text, then watch it land in the list below. The shell injects a
// client built over the shared session token store. Constructed
// without one, the state falls back to building its own RunsApiClient
// over a TokenStore, which rehydrates the same session from browser
// storage; tests can inject a client the same way.
class RunsScreen extends StatefulWidget {
  const RunsScreen({
    super.key,
    this.apiClient,
    this.initialRunId,
    this.onRunOpened,
    this.onRunClosed,
  });

  // The runs client this screen talks through, injected by the shell
  // so the tab shares the signed-in session. Null keeps the
  // self-built default described above.
  final RunsApiClient? apiClient;

  // A run to open on arrival, restored from the URL hash after a
  // refresh. Null (the default) opens nothing.
  final String? initialRunId;

  // Location reports for the app, so the hash can name the open run
  // and return to the plain runs route when it closes.
  final ValueChanged<String>? onRunOpened;
  final VoidCallback? onRunClosed;

  @override
  State<RunsScreen> createState() => _RunsScreenState();
}

class _RunsScreenState extends State<RunsScreen> {
  late final RunsApiClient _apiClient;
  final TextEditingController _sourceController = TextEditingController();

  // Diff run form state (T-H.22): for a repo source, the
  // optional "Review a change instead" expansion. A pull
  // request number or a base and head ref pair names the
  // change; the two namings are mutually exclusive, in the
  // form as on the server.
  final TextEditingController _prController = TextEditingController();
  final TextEditingController _baseRefController = TextEditingController();
  final TextEditingController _headRefController = TextEditingController();
  bool _diffEnabled = false;

  List<RunRecord> _runs = const <RunRecord>[];
  bool _loading = true;
  // The last list load failed; the failure itself pops up in a
  // box on loads the user asked for, and this flag drives the
  // Retry button in the empty state. The 5 second poll stays
  // silent.
  bool _loadFailed = false;

  String _sourceType = 'url';
  String _mode = 'panel';
  String _depth = 'full';
  bool _creating = false;
  Timer? _listPollTimer;

  // While the create dialog is open, this rebuilds it whenever the
  // form state held here changes: the dialog is a separate route, so
  // this state's setState alone never reaches it.
  VoidCallback? _dialogFormRefresh;

  void _refreshDialogForm() {
    final VoidCallback? refresh = _dialogFormRefresh;
    if (refresh != null) {
      refresh();
    }
  }

  // The run whose detail is currently pushed, if any. Guards the
  // hash restore below against opening the same run twice.
  String? _detailRunId;

  @override
  void initState() {
    super.initState();
    _apiClient = widget.apiClient ?? RunsApiClient();
    _sourceController.addListener(_onFormChanged);
    _prController.addListener(_onFormChanged);
    _baseRefController.addListener(_onFormChanged);
    _headRefController.addListener(_onFormChanged);
    _loadRuns();
    final String? restoreId = widget.initialRunId;
    if (restoreId != null && restoreId.isNotEmpty) {
      // Open the restored run once the first frame is up; pushing a
      // route during initState itself is not allowed.
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          _openRunById(restoreId);
        }
      });
    }
  }

  @override
  void didUpdateWidget(RunsScreen oldWidget) {
    super.didUpdateWidget(oldWidget);
    // A hash change (forward, an edited hash) can name a run while
    // the screen is already alive; open it the same way.
    final String? restoreId = widget.initialRunId;
    if (restoreId != null &&
        restoreId.isNotEmpty &&
        restoreId != oldWidget.initialRunId &&
        restoreId != _detailRunId) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) {
          _openRunById(restoreId);
        }
      });
    }
  }

  @override
  void dispose() {
    _listPollTimer?.cancel();
    _sourceController.removeListener(_onFormChanged);
    _sourceController.dispose();
    _prController.removeListener(_onFormChanged);
    _prController.dispose();
    _baseRefController.removeListener(_onFormChanged);
    _baseRefController.dispose();
    _headRefController.removeListener(_onFormChanged);
    _headRefController.dispose();
    super.dispose();
  }

  void _onFormChanged() {
    if (mounted) {
      setState(() {});
    }
    _refreshDialogForm();
  }

  String? get _validationProblem {
    final String source = _sourceController.text.trim();
    if (source.isEmpty) {
      return null;
    }
    switch (_sourceType) {
      case 'url':
        // A bare domain is fine: the address is normalised by
        // the same rules the server applies (see
        // normalizedWebAddress), and the preview under the
        // field shows the address that will be fetched.
        if (normalizedWebAddress('url', source) == null) {
          return 'That does not look like a web address. Type the site\'s name, like alphaflux.net.';
        }
        return null;
      case 'repo':
        if (normalizedWebAddress('repo', source) == null) {
          return 'Enter a repository address, or owner/name.';
        }
        return null;
      case 'text':
        if (source.length < 20) {
          return 'Paste at least 20 characters so the panel has something to inspect.';
        }
        return null;
      default:
        return null;
    }
  }

  // The address the panel will fetch for the current input, when
  // it differs from what was typed: normalisation made visible,
  // so nobody has to guess what a bare domain turns into.
  String? get _fetchPreview {
    if (_sourceType != 'url' && _sourceType != 'repo') {
      return null;
    }
    final String typed = _sourceController.text.trim();
    final String? normalized = normalizedWebAddress(_sourceType, typed);
    if (normalized == null || normalized == typed) {
      return null;
    }
    return 'Will fetch: $normalized';
  }

  // Whether the diff expansion is in play for this form:
  // only a repo source can name a change.
  bool get _diffActive => _sourceType == 'repo' && _diffEnabled;

  int? get _prNumber => int.tryParse(_prController.text.trim());

  bool get _hasRefs =>
      _baseRefController.text.trim().isNotEmpty &&
      _headRefController.text.trim().isNotEmpty;

  bool get _hasAnyRef =>
      _baseRefController.text.trim().isNotEmpty ||
      _headRefController.text.trim().isNotEmpty;

  // The diff naming problem, in plain words, or null when
  // the naming is well formed (or no diff is in play). The
  // server refuses the same shapes; this only saves the
  // round trip.
  String? get _diffProblem {
    if (!_diffActive) {
      return null;
    }
    final bool hasPR = _prController.text.trim().isNotEmpty;
    if (hasPR && _hasAnyRef) {
      return 'Give a pull request number or a base and head ref, not both.';
    }
    if (hasPR) {
      final int? n = _prNumber;
      if (n == null || n <= 0) {
        return 'The pull request number must be a whole number above zero.';
      }
      return null;
    }
    if (_hasAnyRef && !_hasRefs) {
      return 'A change by refs needs both a base ref and a head ref.';
    }
    return 'Name the change: a pull request number, or a base and head ref.';
  }

  bool get _formValid =>
      _sourceController.text.trim().isNotEmpty &&
      _validationProblem == null &&
      _diffProblem == null;

  Future<void> _loadRuns({bool showLoading = true}) async {
    if (showLoading && mounted) {
      setState(() => _loading = true);
    }
    try {
      final List<RunRecord> runs = await _apiClient.listRuns();
      if (mounted) {
        setState(() {
          _runs = runs;
          _loadFailed = false;
        });
      }
    } on ApiException catch (error) {
      if (mounted) {
        setState(() => _loadFailed = true);
        if (showLoading) {
          showErrorPopup(context, error.message);
        }
      }
    } catch (_) {
      if (mounted) {
        setState(() => _loadFailed = true);
        if (showLoading) {
          showErrorPopup(context, 'Runs could not be loaded.');
        }
      }
    } finally {
      if (mounted) {
        setState(() => _loading = false);
        _syncListPolling();
      }
    }
  }

  // While any visible run is still active, refresh the list quietly every
  // 5 seconds so statuses move without a manual reload. Detail screens do
  // their own faster polling.
  void _syncListPolling() {
    final bool anyActive =
        _runs.any((RunRecord run) => runStatusIsActive(run.status));
    if (anyActive && _listPollTimer == null) {
      _listPollTimer = Timer.periodic(const Duration(seconds: 5), (_) {
        _loadRuns(showLoading: false);
      });
    } else if (!anyActive) {
      _listPollTimer?.cancel();
      _listPollTimer = null;
    }
  }

  Future<void> _createRun({VoidCallback? onCreated}) async {
    if (_creating || !_formValid) {
      return;
    }
    setState(() => _creating = true);
    _refreshDialogForm();
    try {
      final RunRecord created = await _apiClient.createRun(
        sourceType: _sourceType,
        source: _sourceController.text,
        prNumber: _diffActive && !_hasAnyRef ? _prNumber : null,
        baseRef: _diffActive && _hasRefs ? _baseRefController.text : null,
        headRef: _diffActive && _hasRefs ? _headRefController.text : null,
        mode: _mode,
        depth: _depth,
      );
      if (!mounted) {
        return;
      }
      setState(() => _sourceController.clear());
      await _loadRuns(showLoading: false);
      if (mounted) {
        onCreated?.call();
        await _openRun(created);
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        showErrorPopup(context, 'The run was not started.');
      }
    } finally {
      if (mounted) {
        setState(() => _creating = false);
      }
      _refreshDialogForm();
    }
  }

  // The create form lives in a centered popup, the family rule from
  // the marketing site: screens stay short, and filling something
  // out happens in a popup that scrolls inside itself. The form
  // state stays in this state object; the dialog rebuilds through
  // _dialogFormRefresh whenever that state changes.
  Future<void> _openCreateDialog() async {
    await showAppPopup<void>(
      context,
      child: StatefulBuilder(
        builder: (BuildContext context, StateSetter setDialogState) {
          _dialogFormRefresh = () {
            if (context.mounted) {
              setDialogState(() {});
            }
          };
          return _CreateRunCard(
            sourceType: _sourceType,
            controller: _sourceController,
            creating: _creating,
            validationProblem: _validationProblem,
            fetchPreview: _fetchPreview,
            formValid: _formValid,
            diffEnabled: _diffEnabled,
            diffProblem: _diffProblem,
            prController: _prController,
            baseRefController: _baseRefController,
            headRefController: _headRefController,
            onDiffToggled: (bool enabled) {
              setState(() => _diffEnabled = enabled);
              _refreshDialogForm();
            },
            onTypeChanged: (String type) {
              setState(() => _sourceType = type);
              _refreshDialogForm();
            },
            mode: _mode,
            depth: _depth,
            onModeChanged: (String mode) {
              setState(() => _mode = mode);
              _refreshDialogForm();
            },
            onDepthChanged: (String depth) {
              setState(() => _depth = depth);
              _refreshDialogForm();
            },
            onCreate: () {
              _createRun(
                onCreated: () {
                  if (context.mounted) {
                    Navigator.of(context).pop();
                  }
                },
              );
            },
          );
        },
      ),
    );
    _dialogFormRefresh = null;
  }

  Future<void> _openRun(RunRecord run) async {
    _detailRunId = run.id;
    widget.onRunOpened?.call(run.id);
    await showRunDetailLayer(
      context,
      apiClient: _apiClient,
      runId: run.id,
      initialRun: run,
    );
    _detailRunId = null;
    widget.onRunClosed?.call();
    if (mounted) {
      await _loadRuns(showLoading: false);
    }
  }

  // Opens a run's detail from its id alone, for hash restores where
  // no list record is at hand. The detail screen loads the run
  // itself and shows its loading state until it lands.
  Future<void> _openRunById(String runId) async {
    if (_detailRunId == runId) {
      return;
    }
    _detailRunId = runId;
    widget.onRunOpened?.call(runId);
    await showRunDetailLayer(
      context,
      apiClient: _apiClient,
      runId: runId,
    );
    _detailRunId = null;
    widget.onRunClosed?.call();
    if (mounted) {
      await _loadRuns(showLoading: false);
    }
  }

  // The pull reloads the list quietly: no spinner swap. The create
  // form lives in a dialog now, which a pull cannot reach, and a
  // half-typed source survives in its controller either way. The
  // app update check runs after the reload.
  Future<void> _handlePullRefresh() {
    return AppRefresher.refreshDataThenCheck(
      () => _loadRuns(showLoading: false),
    );
  }

  @override
  Widget build(BuildContext context) {
    final bool phone = MediaQuery.sizeOf(context).width < 700;
    return PullRefresh(
      onRefresh: _handlePullRefresh,
      child: SingleChildScrollView(
        physics: const AlwaysScrollableScrollPhysics(),
        padding: EdgeInsets.fromLTRB(phone ? 14 : 20, phone ? 16 : 24, phone ? 14 : 20, phone ? 28 : 36),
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
                      eyebrow: 'Inspection panel',
                      title: 'Runs',
                      body: 'Hand the five critics a page, a repository, or pasted text. Findings, consensus, and exports collect here.',
                    ),
                  ),
                  IconButton(
                    onPressed: _loading ? null : () => _loadRuns(),
                    tooltip: 'Refresh runs',
                    icon: const Icon(Icons.refresh),
                  ),
                ],
              ),
              SizedBox(height: phone ? 16 : 24),
              Row(
                children: <Widget>[
                  ElevatedButton.icon(
                    onPressed: _creating ? null : _openCreateDialog,
                    icon: const Icon(Icons.add),
                    label: const Text('New run'),
                  ),
                ],
              ),
              const SizedBox(height: 20),
              _buildRunList(),
            ],
          ),
        ),
      ),
    ),
    );
  }

  Widget _buildRunList() {
    if (_loading && _runs.isEmpty) {
      return const AppCard(
        padding: EdgeInsets.symmetric(horizontal: 24, vertical: 34),
        child: Row(
          children: <Widget>[
            SizedBox(
              width: 22,
              height: 22,
              child: CircularProgressIndicator(strokeWidth: 2.4),
            ),
            SizedBox(width: 14),
            Text(
              'Loading runs...',
              style: TextStyle(color: AppColors.muted, fontSize: 14),
            ),
          ],
        ),
      );
    }
    if (_runs.isEmpty) {
      return AppCard(
        color: AppColors.surfaceRaised,
        padding: const EdgeInsets.symmetric(horizontal: 28, vertical: 38),
        child: Column(
          children: <Widget>[
            Container(
              width: 64,
              height: 64,
              decoration: BoxDecoration(
                color: AppColors.accentSoft,
                borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
                border: Border.all(
                  color: AppColors.accent,
                  width: AppGeometry.controlBorderWidth,
                ),
                boxShadow: const <BoxShadow>[AppGeometry.hardShadowSmall],
              ),
              child: const Icon(
                Icons.manage_search_outlined,
                color: AppColors.text,
                size: 31,
              ),
            ),
            const SizedBox(height: 22),
            Text(
              'No runs yet',
              style: Theme.of(context).textTheme.headlineMedium,
            ),
            const SizedBox(height: 10),
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 560),
              child: const Text(
                'Start your first run with the New run button above. Every run the panel works on will be listed here with its findings and exports.',
                textAlign: TextAlign.center,
                style: TextStyle(
                  color: AppColors.muted,
                  fontSize: 15,
                  height: 1.55,
                ),
              ),
            ),
            if (_loadFailed) ...<Widget>[
              const SizedBox(height: 18),
              OutlinedButton.icon(
                onPressed: () => _loadRuns(),
                icon: const Icon(Icons.refresh, size: 18),
                label: const Text('Retry'),
              ),
            ],
          ],
        ),
      );
    }
    return Column(
      children: <Widget>[
        for (final RunRecord run in _runs) ...<Widget>[
          _RunCard(run: run, onTap: () => _openRun(run)),
          if (run != _runs.last) const SizedBox(height: 14),
        ],
      ],
    );
  }
}

class _CreateRunCard extends StatelessWidget {
  const _CreateRunCard({
    required this.sourceType,
    required this.controller,
    required this.creating,
    required this.validationProblem,
    required this.fetchPreview,
    required this.formValid,
    required this.onTypeChanged,
    required this.onCreate,
    required this.diffEnabled,
    required this.diffProblem,
    required this.prController,
    required this.baseRefController,
    required this.headRefController,
    required this.onDiffToggled,
    required this.mode,
    required this.depth,
    required this.onModeChanged,
    required this.onDepthChanged,
  });

  final String sourceType;
  final TextEditingController controller;
  final bool creating;
  final String? validationProblem;
  final String? fetchPreview;
  final bool formValid;
  final ValueChanged<String> onTypeChanged;
  final VoidCallback onCreate;
  final String mode;
  final String depth;
  final ValueChanged<String> onModeChanged;
  final ValueChanged<String> onDepthChanged;

  // Diff run expansion (T-H.22): only rendered for a repo
  // source. The controllers and toggle are owned by the
  // screen state, like the source field's.
  final bool diffEnabled;
  final String? diffProblem;
  final TextEditingController prController;
  final TextEditingController baseRefController;
  final TextEditingController headRefController;
  final ValueChanged<bool> onDiffToggled;

  @override
  Widget build(BuildContext context) {
    return AppCard(
      color: AppColors.surfaceRaised,
      padding: EdgeInsets.all(MediaQuery.sizeOf(context).width < 700 ? 16 : 22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.play_circle_outline,
                color: AppColors.accent,
                size: 22,
              ),
              const SizedBox(width: 10),
              Text(
                'Start a run',
                style: Theme.of(context).textTheme.titleLarge,
              ),
            ],
          ),
          const SizedBox(height: 8),
          Text(
            'Pick what the panel should inspect, give it the source, and the run starts immediately.',
            style: Theme.of(context).textTheme.bodyMedium,
          ),
          const SizedBox(height: 18),
          const Text(
            'SOURCE TYPE',
            style: TextStyle(
              color: AppColors.muted,
              fontSize: 11,
              fontWeight: FontWeight.w700,
              letterSpacing: 0.7,
            ),
          ),
          const SizedBox(height: 8),
          LayoutBuilder(
            builder: (BuildContext context, BoxConstraints constraints) {
              const List<_SourceTypeOption> options = <_SourceTypeOption>[
                _SourceTypeOption(
                  value: 'url',
                  label: 'Web page',
                  icon: Icons.link_outlined,
                ),
                _SourceTypeOption(
                  value: 'repo',
                  label: 'Repository',
                  icon: Icons.folder_copy_outlined,
                ),
                _SourceTypeOption(
                  value: 'text',
                  label: 'Pasted text',
                  icon: Icons.notes_outlined,
                ),
              ];
              final List<Widget> tiles = options
                  .map(
                    (_SourceTypeOption option) => _SourceTypeTile(
                      option: option,
                      selected: sourceType == option.value,
                      onTap: () => onTypeChanged(option.value),
                    ),
                  )
                  .toList(growable: false);
              if (constraints.maxWidth < 620) {
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    for (int i = 0; i < tiles.length; i++) ...<Widget>[
                      if (i > 0) const SizedBox(height: 8),
                      tiles[i],
                    ],
                  ],
                );
              }
              return Row(
                children: <Widget>[
                  for (int i = 0; i < tiles.length; i++) ...<Widget>[
                    if (i > 0) const SizedBox(width: 10),
                    Expanded(child: tiles[i]),
                  ],
                ],
              );
            },
          ),
          const SizedBox(height: 16),
          TextField(
            controller: controller,
            textInputAction:
                sourceType == 'text' ? TextInputAction.newline : TextInputAction.done,
            keyboardType:
                sourceType == 'text' ? TextInputType.multiline : TextInputType.url,
            minLines: sourceType == 'text' ? 4 : 1,
            maxLines: sourceType == 'text' ? 8 : 1,
            style: const TextStyle(color: AppColors.text, fontSize: 16),
            decoration: AppInput.decoration(
              label: _fieldLabel,
              hint: _fieldHint,
              icon: _fieldIcon,
            ),
            onSubmitted: sourceType == 'text' ? null : (_) => onCreate(),
          ),
          if (fetchPreview != null) ...<Widget>[
            const SizedBox(height: 8),
            Text(
              fetchPreview!,
              style: const TextStyle(
                color: AppColors.accent,
                fontSize: 12.5,
                height: 1.4,
              ),
            ),
          ],
          if (sourceType == 'repo') ...<Widget>[
            const SizedBox(height: 16),
            DiffRunFields(
              enabled: diffEnabled,
              onToggled: onDiffToggled,
              prController: prController,
              baseRefController: baseRefController,
              headRefController: headRefController,
              problem: diffProblem,
            ),
          ],
          const SizedBox(height: 16),
          const Text(
            'REVIEW MODE',
            style: TextStyle(
              color: AppColors.muted,
              fontSize: 11,
              fontWeight: FontWeight.w700,
              letterSpacing: 0.7,
            ),
          ),
          const SizedBox(height: 8),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              ChoiceChip(
                label: const Text('Full Panel (5 critics)'),
                selected: mode == 'panel',
                onSelected: (_) => onModeChanged('panel'),
              ),
              ChoiceChip(
                label: const Text('Fast (1 critic)'),
                selected: mode == 'single',
                onSelected: (_) => onModeChanged('single'),
              ),
            ],
          ),
          const SizedBox(height: 6),
          const Text(
            '5 critics: multi-critic consensus; 1 critic: ~5x faster with all static tools and checks.',
            style: TextStyle(
              color: AppColors.muted,
              fontSize: 12,
              height: 1.35,
            ),
          ),
          const SizedBox(height: 14),
          const Text(
            'DEPTH',
            style: TextStyle(
              color: AppColors.muted,
              fontSize: 11,
              fontWeight: FontWeight.w700,
              letterSpacing: 0.7,
            ),
          ),
          const SizedBox(height: 8),
          Wrap(
            spacing: 8,
            runSpacing: 8,
            children: <Widget>[
              ChoiceChip(
                label: const Text('Full'),
                selected: depth == 'full',
                onSelected: (_) => onDepthChanged('full'),
              ),
              ChoiceChip(
                label: const Text('Standard'),
                selected: depth == 'standard',
                onSelected: (_) => onDepthChanged('standard'),
              ),
              ChoiceChip(
                label: const Text('Quick'),
                selected: depth == 'quick',
                onSelected: (_) => onDepthChanged('quick'),
              ),
            ],
          ),
          const SizedBox(height: 14),
          Row(
            crossAxisAlignment: CrossAxisAlignment.center,
            children: <Widget>[
              Expanded(
                child: Text(
                  validationProblem ?? _idleHint,
                  style: TextStyle(
                    color: validationProblem == null
                        ? AppColors.muted
                        : AppColors.warn,
                    fontSize: 12.5,
                    height: 1.4,
                  ),
                ),
              ),
              const SizedBox(width: 12),
              ElevatedButton.icon(
                onPressed: creating || !formValid ? null : onCreate,
                icon: creating
                    ? const SizedBox(
                        width: 18,
                        height: 18,
                        child: CircularProgressIndicator(strokeWidth: 2.2),
                      )
                    : const Icon(Icons.play_arrow_outlined, size: 19),
                label: Text(creating ? 'Starting' : 'Start run'),
              ),
            ],
          ),
        ],
      ),
    );
  }

  String get _fieldLabel {
    switch (sourceType) {
      case 'repo':
        return 'Repository';
      case 'text':
        return 'Text to inspect';
      case 'url':
      default:
        return 'Page address';
    }
  }

  String get _fieldHint {
    switch (sourceType) {
      case 'repo':
        return 'Example: https://github.com/owner/project';
      case 'text':
        return 'Paste the text the panel should inspect';
      case 'url':
      default:
        return 'Example: alphaflux.net';
    }
  }

  IconData get _fieldIcon {
    switch (sourceType) {
      case 'repo':
        return Icons.folder_copy_outlined;
      case 'text':
        return Icons.notes_outlined;
      case 'url':
      default:
        return Icons.link_outlined;
    }
  }

  String get _idleHint {
    switch (sourceType) {
      case 'repo':
        return 'A repository address, or owner/name.';
      case 'text':
        return 'The panel reads the text exactly as pasted.';
      case 'url':
      default:
        return 'Just the site\'s name works. The panel fetches and flattens the page.';
    }
  }
}

class _SourceTypeOption {
  const _SourceTypeOption({
    required this.value,
    required this.label,
    required this.icon,
  });

  final String value;
  final String label;
  final IconData icon;
}

class _SourceTypeTile extends StatelessWidget {
  const _SourceTypeTile({
    required this.option,
    required this.selected,
    required this.onTap,
  });

  final _SourceTypeOption option;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Material(
      color: selected ? AppColors.accentSoft : AppColors.surface,
      borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
        child: Container(
          constraints: const BoxConstraints(minHeight: 52),
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
            border: Border.all(
              color: selected ? AppColors.accent : AppColors.border,
              width: AppGeometry.controlBorderWidth,
            ),
            boxShadow: selected
                ? const <BoxShadow>[AppGeometry.hardShadowSmall]
                : null,
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: <Widget>[
              Icon(
                option.icon,
                color: selected ? AppColors.accent : AppColors.muted,
                size: 20,
              ),
              const SizedBox(width: 10),
              Flexible(
                child: Text(
                  option.label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: TextStyle(
                    color: selected ? AppColors.text : AppColors.muted,
                    fontSize: 14,
                    fontWeight: FontWeight.w700,
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

class _RunCard extends StatelessWidget {
  const _RunCard({required this.run, required this.onTap});

  final RunRecord run;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final bool active = runStatusIsActive(run.status);
    return Material(
      color: Colors.transparent,
      child: InkWell(
        onTap: onTap,
        borderRadius: BorderRadius.circular(14),
        child: AppCard(
          padding: EdgeInsets.all(MediaQuery.sizeOf(context).width < 700 ? 16 : 20),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Container(
                    width: 44,
                    height: 44,
                    decoration: BoxDecoration(
                      color: AppColors.accentSoft,
                      borderRadius:
                          BorderRadius.circular(AppGeometry.panelRadius),
                      border: Border.all(color: AppColors.accent, width: 2),
                    ),
                    child: Icon(
                      runSourceIcon(run.sourceType),
                      color: AppColors.text,
                      size: 21,
                    ),
                  ),
                  const SizedBox(width: 13),
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        Text(
                          runSourceTypeLabel(run.sourceType),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis,
                          style: Theme.of(context).textTheme.titleMedium,
                        ),
                        const SizedBox(height: 4),
                        Builder(
                          builder: (BuildContext context) {
                            final String dur =
                                formatDurationSec(run.durationSec);
                            final String modeTag =
                                run.mode.trim().toLowerCase() == 'single'
                                    ? ' | 1 critic'
                                    : '';
                            final String durTag =
                                dur.isEmpty ? '' : ' | Duration $dur';
                            return Text(
                              'Started ${formatRunDate(run.createdAt)}$durTag$modeTag',
                              style: const TextStyle(
                                color: AppColors.muted,
                                fontSize: 12.5,
                                height: 1.35,
                              ),
                            );
                          },
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(width: 10),
                  Column(
                    crossAxisAlignment: CrossAxisAlignment.end,
                    children: <Widget>[
                      RunStatusChip(status: run.status),
                      if (run.isDiff) ...<Widget>[
                        const SizedBox(height: 6),
                        const DiffChip(),
                      ],
                    ],
                  ),
                ],
              ),
              const SizedBox(height: 14),
              Text(
                run.source.isEmpty ? 'No source recorded.' : run.source,
                maxLines: 2,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(
                  color: AppColors.muted,
                  fontSize: 13.5,
                  height: 1.45,
                ),
              ),
              if (runStatusIsFailed(run.status) &&
                  run.failureReason.isNotEmpty) ...<Widget>[
                const SizedBox(height: 8),
                Text(
                  run.failureReason,
                  maxLines: 3,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    color: AppColors.warn,
                    fontSize: 13,
                    height: 1.45,
                  ),
                ),
              ],
              if (active) ...<Widget>[
                const SizedBox(height: 12),
                Row(
                  children: <Widget>[
                    Expanded(
                      child: ClipRRect(
                        borderRadius:
                            BorderRadius.circular(AppGeometry.pillRadius),
                        child: LinearProgressIndicator(
                          value: (run.progress.clamp(0, 100)) / 100,
                          minHeight: 10,
                          backgroundColor: AppColors.surface,
                          color: AppColors.accent,
                        ),
                      ),
                    ),
                    const SizedBox(width: 10),
                    Text(
                      '${run.progress.clamp(0, 100)}%',
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 12.5,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                  ],
                ),
              ],
              const SizedBox(height: 14),
              Row(
                children: <Widget>[
                  if (active) ...<Widget>[
                    const SizedBox(
                      width: 16,
                      height: 16,
                      child: CircularProgressIndicator(strokeWidth: 2),
                    ),
                    const SizedBox(width: 9),
                    const Expanded(
                      child: Text(
                        'Panel is working on this run',
                        style: TextStyle(
                          color: AppColors.muted,
                          fontSize: 12.5,
                        ),
                      ),
                    ),
                  ] else
                    const Spacer(),
                  const Text(
                    'View run',
                    style: TextStyle(
                      color: AppColors.accentText,
                      fontSize: 13,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  const SizedBox(width: 4),
                  const Icon(
                    Icons.chevron_right,
                    color: AppColors.accent,
                    size: 19,
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }
}
