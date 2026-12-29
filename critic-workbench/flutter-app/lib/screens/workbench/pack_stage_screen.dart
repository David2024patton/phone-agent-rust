import 'package:flutter/material.dart';

import '../../api/auth_gateway.dart';
import '../../api/models.dart';
import '../../pack_stage_api.dart';
import '../../refresh/app_refresher.dart';
import '../../theme/app_theme.dart';
import '../../widgets/app_card.dart';
import '../../widgets/app_popup.dart';
import '../../widgets/pull_refresh.dart';
import '../../widgets/section_heading.dart';
import '../../widgets/status_chip.dart';

// The Pack Stage section (Lane E): the operator's view of
// the pack-fed pipeline. It reads five admin doors and shows
// what they report, in plain language: the pack pipeline and
// sandbox stage switch postures, the pack tools readiness,
// the judge shelf with each fit's numbers and calibration
// verdict, and the recent calibrations with their bundles.
//
// The doors are admin-only, so the section gates on the
// session role the server itself gates on (owner or admin):
// the shell only shows the tile to those roles, and this
// screen checks again and makes no door calls for anyone
// else, showing the plain operator note instead.
//
// Numbers render exactly as the doors report them; the
// wording lives in pack_stage_models.dart with the contract.
// Every failure pops up through showErrorPopup, per the
// refusal rule; a card whose door failed says so standing,
// never a guessed value.
class PackStageScreen extends StatefulWidget {
  const PackStageScreen({super.key, required this.api, required this.profile});

  final PackStageApi api;
  final UserProfile profile;

  @override
  State<PackStageScreen> createState() => _PackStageScreenState();
}

class _PackStageScreenState extends State<PackStageScreen> {
  PackShelf? _shelf;
  PackCalibrationList? _calibrations;
  PackPipelineState? _pipeline;
  SandboxStageState? _sandbox;
  bool _loading = true;
  bool _loadFailed = false;
  String? _openingBundleId;

  bool get _privileged => packStageIsPrivileged(widget.profile.role);

  @override
  void initState() {
    super.initState();
    _load();
  }

  // Loads the four door answers. Each door is tried on its
  // own: what loaded renders, what failed leaves its card in
  // the could-not-be-loaded state, and the first failure pops
  // up once, the dashboard's shape for its sub-loads.
  Future<void> _load() async {
    if (!_privileged) {
      if (mounted) {
        setState(() => _loading = false);
      }
      return;
    }
    if (mounted) {
      setState(() => _loading = true);
    }
    String? failure;
    PackShelf? shelf;
    try {
      shelf = await widget.api.fetchShelf();
    } on ApiException catch (error) {
      failure ??= error.message;
    } catch (_) {
      failure ??= 'The judge shelf could not be loaded.';
    }
    PackCalibrationList? calibrations;
    try {
      calibrations = await widget.api.fetchCalibrations();
    } on ApiException catch (error) {
      failure ??= error.message;
    } catch (_) {
      failure ??= 'The pack calibrations could not be loaded.';
    }
    PackPipelineState? pipeline;
    try {
      pipeline = await widget.api.fetchPackPipeline();
    } on ApiException catch (error) {
      failure ??= error.message;
    } catch (_) {
      failure ??= 'The pack pipeline state could not be loaded.';
    }
    SandboxStageState? sandbox;
    try {
      sandbox = await widget.api.fetchSandboxStage();
    } on ApiException catch (error) {
      failure ??= error.message;
    } catch (_) {
      failure ??= 'The sandbox stage state could not be loaded.';
    }
    if (!mounted) {
      return;
    }
    setState(() {
      _shelf = shelf;
      _calibrations = calibrations;
      _pipeline = pipeline;
      _sandbox = sandbox;
      _loadFailed = shelf == null &&
          calibrations == null &&
          pipeline == null &&
          sandbox == null;
      _loading = false;
    });
    if (failure != null) {
      showErrorPopup(context, failure);
    }
  }

  Future<void> _handlePullRefresh() {
    return AppRefresher.refreshDataThenCheck(_load);
  }

  // Reads one bundle's manifest by id and shows it in the
  // shared popup. The calibration rows name the ids; there
  // is no bundle list door to browse instead.
  Future<void> _openBundle(String bundleId) async {
    if (_openingBundleId != null) {
      return;
    }
    setState(() => _openingBundleId = bundleId);
    try {
      final PackBundleManifest bundle = await widget.api.fetchBundle(bundleId);
      if (!mounted) {
        return;
      }
      await showAppPopup<void>(
        context,
        child: _BundleCard(bundle: bundle),
      );
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        showErrorPopup(context, 'The pack bundle could not be loaded.');
      }
    } finally {
      if (mounted) {
        setState(() => _openingBundleId = null);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    return PullRefresh(
      onRefresh: _handlePullRefresh,
      child: SingleChildScrollView(
        physics: const AlwaysScrollableScrollPhysics(),
        padding: const EdgeInsets.fromLTRB(20, 24, 20, 36),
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
                        eyebrow: 'Pack pipeline',
                        title: 'Pack Stage',
                        body:
                            'How repo runs are packed and judged: the switch postures, the judge shelf with its fit numbers, and the calibrations on record.',
                      ),
                    ),
                    IconButton(
                      onPressed: _loading ? null : _load,
                      tooltip: 'Refresh pack stage',
                      icon: const Icon(Icons.refresh),
                    ),
                  ],
                ),
                const SizedBox(height: 24),
                if (!_privileged)
                  _buildOperatorNote()
                else if (_loading &&
                    _shelf == null &&
                    _calibrations == null &&
                    _pipeline == null &&
                    _sandbox == null)
                  const Padding(
                    padding: EdgeInsets.symmetric(vertical: 48),
                    child: Center(child: CircularProgressIndicator()),
                  )
                else if (_loadFailed) ...<Widget>[
                  const Text(
                    'The pack stage could not be loaded.',
                    style: TextStyle(color: AppColors.muted, fontSize: 14),
                  ),
                  const SizedBox(height: 16),
                  OutlinedButton.icon(
                    onPressed: _load,
                    icon: const Icon(Icons.refresh, size: 18),
                    label: const Text('Try again'),
                  ),
                ] else ...<Widget>[
                  _buildPipelineCard(),
                  const SizedBox(height: 20),
                  _buildShelfCard(),
                  const SizedBox(height: 20),
                  _buildActivityCard(),
                ],
              ],
            ),
          ),
        ),
      ),
    );
  }

  // The standing note for a signed-in member: the section
  // exists, and it is not theirs to operate.
  Widget _buildOperatorNote() {
    return AppCard(
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.lock_outlined,
                color: AppColors.accentText,
                size: 20,
              ),
              const SizedBox(width: 10),
              Text(
                'Operator section',
                style: Theme.of(context).textTheme.titleMedium,
              ),
            ],
          ),
          const SizedBox(height: 8),
          const Text(
            'The pack stage is run by the workbench operators. Its doors answer owner and admin accounts only, so there is nothing here for a member account to see or change.',
            style: TextStyle(color: AppColors.muted, fontSize: 14, height: 1.5),
          ),
        ],
      ),
    );
  }

  Widget _buildPipelineCard() {
    final PackPipelineState? pipeline = _pipeline;
    final SandboxStageState? sandbox = _sandbox;
    final PackShelf? shelf = _shelf;
    return AppCard(
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.tune_outlined,
                color: AppColors.accentText,
                size: 20,
              ),
              const SizedBox(width: 10),
              Text(
                'Pipeline state',
                style: Theme.of(context).textTheme.titleMedium,
              ),
            ],
          ),
          const SizedBox(height: 16),
          if (pipeline == null)
            const _MutedLine('The pack pipeline state could not be loaded.')
          else ...<Widget>[
            _MutedLine(packPipelineStateLine(pipeline)),
            if (!pipeline.storageConfigured)
              const _MutedLine(
                'The pipeline switch storage is not attached on this server, so the server config layer decides the posture.',
              ),
          ],
          const SizedBox(height: 12),
          if (sandbox == null)
            const _MutedLine('The sandbox stage state could not be loaded.')
          else ...<Widget>[
            _MutedLine(packSandboxStateLine(sandbox)),
            if (!sandbox.storageConfigured)
              const _MutedLine(
                'The sandbox switch storage is not attached on this server, so the server config layer decides the posture.',
              ),
          ],
          const SizedBox(height: 12),
          if (shelf == null)
            const _MutedLine('The pack tools state could not be checked.')
          else if (shelf.configured)
            const _MutedLine(
              'Pack tools: configured on this server. The audit pack scripts are present and the shelf storage is attached.',
            )
          else
            const _MutedLine(
              'Pack tools: not configured on this server. The audit pack scripts are not in place or the shelf storage is not attached, so no judge can be fitted or calibrated yet.',
            ),
        ],
      ),
    );
  }

  Widget _buildShelfCard() {
    final PackShelf? shelf = _shelf;
    final List<PackCalibrationEntry> calibrations =
        _calibrations?.calibrations ?? const <PackCalibrationEntry>[];
    return AppCard(
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.balance_outlined,
                color: AppColors.accentText,
                size: 20,
              ),
              const SizedBox(width: 10),
              Text(
                'Judge shelf',
                style: Theme.of(context).textTheme.titleMedium,
              ),
            ],
          ),
          const SizedBox(height: 16),
          if (shelf == null)
            const _MutedLine('The judge shelf could not be loaded.')
          else if (!shelf.configured)
            const _MutedLine(
              'The shelf cannot hold a fit yet: the pack tools are not configured on this server. An operator sets the audit pack scripts directory on the server first; then a judge can be fitted.',
            )
          else if (shelf.judges.isEmpty)
            const _MutedLine(
              'No judge is on the shelf yet. Fitting a judge measures the judge server and records what it can really hold: its trained max, what it serves, the window a pack may plan against, and the slice budget. An operator fits one through the judge fit door; until then, pack-fed runs refuse by name instead of guessing.',
            )
          else
            for (int i = 0; i < shelf.judges.length; i++) ...<Widget>[
              _JudgeRow(
                fit: shelf.judges[i],
                calibration: calibrationForJudge(
                  calibrations,
                  shelf.judges[i].id,
                ),
              ),
              if (i != shelf.judges.length - 1) const Divider(height: 26),
            ],
        ],
      ),
    );
  }

  Widget _buildActivityCard() {
    final PackCalibrationList? list = _calibrations;
    final List<PackCalibrationEntry> entries = list == null
        ? const <PackCalibrationEntry>[]
        : calibrationsNewestFirst(list.calibrations);
    return AppCard(
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.history_outlined,
                color: AppColors.accentText,
                size: 20,
              ),
              const SizedBox(width: 10),
              Text(
                'Recent pack activity',
                style: Theme.of(context).textTheme.titleMedium,
              ),
            ],
          ),
          const SizedBox(height: 8),
          const Text(
            'The calibrations on record, newest first. A bundle appears here through the calibration that used it; tap a bundle line to read its manifest.',
            style: TextStyle(color: AppColors.muted, fontSize: 13, height: 1.5),
          ),
          const SizedBox(height: 16),
          if (list == null)
            const _MutedLine('The pack calibrations could not be loaded.')
          else if (!list.configured)
            const _MutedLine(
              'The calibration store is not attached on this server, so no verdicts can be kept yet.',
            )
          else if (entries.isEmpty)
            const _MutedLine(
              'No calibrations recorded yet. A calibration compares the pack counts against the judge server count for one judge, and its verdict is kept here.',
            )
          else
            for (int i = 0; i < entries.length; i++) ...<Widget>[
              _CalibrationRow(
                entry: entries[i],
                opening: _openingBundleId == entries[i].bundleId,
                onOpenBundle: entries[i].bundleId.isEmpty
                    ? null
                    : () => _openBundle(entries[i].bundleId),
              ),
              if (i != entries.length - 1) const Divider(height: 26),
            ],
        ],
      ),
    );
  }
}

// A standing muted paragraph, the card body shape.
class _MutedLine extends StatelessWidget {
  const _MutedLine(this.text);

  final String text;

  @override
  Widget build(BuildContext context) {
    return Text(
      text,
      style: const TextStyle(color: AppColors.muted, fontSize: 14, height: 1.5),
    );
  }
}

// One shelved judge: its name and counting label, the fit
// numbers, and its calibration state.
class _JudgeRow extends StatelessWidget {
  const _JudgeRow({required this.fit, required this.calibration});

  final JudgeFitEntry fit;
  final PackCalibrationEntry? calibration;

  @override
  Widget build(BuildContext context) {
    final PackCalibrationEntry? cal = calibration;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Row(
          children: <Widget>[
            Expanded(
              child: Text(
                packFitTitle(fit),
                style: const TextStyle(
                  color: AppColors.text,
                  fontSize: 15,
                  fontWeight: FontWeight.w800,
                ),
              ),
            ),
            if (fit.contextSource.isNotEmpty)
              StatusChip(
                label: fit.contextSource,
                color: AppColors.accentText,
                backgroundColor: AppColors.accentSoft,
              ),
          ],
        ),
        const SizedBox(height: 6),
        _MutedLine(
          <String>[
            if (fit.kind.isNotEmpty) 'Kind ${fit.kind}',
            if (fit.server.isNotEmpty) 'Server ${fit.server}',
            if (fit.baseUrl.isNotEmpty) fit.baseUrl,
          ].join(', '),
        ),
        const SizedBox(height: 4),
        _MutedLine(packFitNumbersLine(fit)),
        const SizedBox(height: 4),
        _MutedLine(packFitCountingLine(fit)),
        if (fit.instructionsTokens > 0 ||
            fit.outputReserveTokens > 0) ...<Widget>[
          const SizedBox(height: 4),
          _MutedLine(
            'Instructions: ${fit.instructionsTokens} tokens. Output reserve: ${fit.outputReserveTokens} tokens.',
          ),
        ],
        if (fit.gpuPoolVramBytes != null ||
            fit.gpuPoolFreeVramBytes != null) ...<Widget>[
          const SizedBox(height: 4),
          _MutedLine(
            'GPU pool: ${packNumberText(fit.gpuPoolFreeVramBytes)} free of ${packNumberText(fit.gpuPoolVramBytes)} bytes.',
          ),
        ],
        const SizedBox(height: 4),
        _MutedLine(
          'Fitted ${fit.fittedAt}'
          '${fit.hasPrevious && fit.previousFittedAt.isNotEmpty ? ', replacing a fit from ${fit.previousFittedAt}' : ''}'
          '${fit.updatedBy.isNotEmpty ? ', by ${fit.updatedBy}' : ''}.',
        ),
        const SizedBox(height: 4),
        _MutedLine(packFitDriftLine(fit)),
        if (fit.driftState == 'drift')
          for (final String line in fit.driftLines) _MutedLine(line),
        const SizedBox(height: 4),
        if (cal == null)
          const _MutedLine(
            'Calibration: not calibrated yet. Pack dispatch refuses an uncalibrated judge by name.',
          )
        else ...<Widget>[
          _MutedLine(packCalibrationSummary(cal)),
          _MutedLine('Calibrated ${cal.calibratedAt}.'),
        ],
      ],
    );
  }
}

// One calibration in the activity list: the judge it
// belongs to, the verdict summary, and the bundle it used,
// tappable to the bundle's manifest.
class _CalibrationRow extends StatelessWidget {
  const _CalibrationRow({
    required this.entry,
    required this.opening,
    required this.onOpenBundle,
  });

  final PackCalibrationEntry entry;
  final bool opening;
  final VoidCallback? onOpenBundle;

  @override
  Widget build(BuildContext context) {
    final PackCalibrationPrevious? previous = entry.previous;
    final String title = entry.judge.isNotEmpty
        ? entry.judge
        : (entry.model.isNotEmpty ? entry.model : entry.id);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Row(
          children: <Widget>[
            Expanded(
              child: Text(
                title,
                style: const TextStyle(
                  color: AppColors.text,
                  fontSize: 15,
                  fontWeight: FontWeight.w800,
                ),
              ),
            ),
            StatusChip(
              label: packCalibrationVerdictWord(entry.verdict),
              color: entry.verdict == 'CALIBRATED'
                  ? AppColors.success
                  : (entry.verdict == 'MISCALIBRATED'
                      ? AppColors.danger
                      : AppColors.muted),
              backgroundColor: entry.verdict == 'CALIBRATED'
                  ? AppColors.successSoft
                  : (entry.verdict == 'MISCALIBRATED'
                      ? AppColors.dangerSoft
                      : AppColors.surfaceRaised),
            ),
          ],
        ),
        const SizedBox(height: 6),
        _MutedLine(packCalibrationSummary(entry)),
        const SizedBox(height: 4),
        _MutedLine(
          'Counting before: ${entry.countingBefore.isEmpty ? 'not reported' : entry.countingBefore}. '
          'Calibrated ${entry.calibratedAt}.',
        ),
        if (entry.packFile.isNotEmpty) ...<Widget>[
          const SizedBox(height: 4),
          _MutedLine('Pack file: ${entry.packFile}.'),
        ],
        if (entry.sourceStamp.isNotEmpty) ...<Widget>[
          const SizedBox(height: 4),
          _MutedLine('Source stamp: ${entry.sourceStamp}.'),
        ],
        if (previous != null) ...<Widget>[
          const SizedBox(height: 4),
          _MutedLine(
            'Before that: ${packCalibrationVerdictWord(previous.verdict)}'
            '${previous.verdict == 'MISCALIBRATED' ? ', factor ${packNumText(previous.factor)}' : ''}, '
            'at ${previous.calibratedAt}.',
          ),
        ],
        if (onOpenBundle != null) ...<Widget>[
          const SizedBox(height: 8),
          Align(
            alignment: Alignment.centerLeft,
            child: OutlinedButton.icon(
              onPressed: opening ? null : onOpenBundle,
              icon: opening
                  ? const SizedBox(
                      width: 16,
                      height: 16,
                      child: CircularProgressIndicator(strokeWidth: 2.2),
                    )
                  : const Icon(Icons.inventory_2_outlined, size: 18),
              label: Text('Bundle ${entry.bundleId}'),
            ),
          ),
        ],
      ],
    );
  }
}

// The bundle manifest popup's card: the build's shape and
// the verify gate's verdicts, as the manifest reports them.
class _BundleCard extends StatelessWidget {
  const _BundleCard({required this.bundle});

  final PackBundleManifest bundle;

  @override
  Widget build(BuildContext context) {
    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.inventory_2_outlined,
                color: AppColors.accentText,
                size: 20,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  'Pack bundle',
                  style: Theme.of(context).textTheme.titleMedium,
                ),
              ),
            ],
          ),
          const SizedBox(height: 8),
          _MutedLine('Bundle ${bundle.id}.'),
          const SizedBox(height: 4),
          _MutedLine(packBundleSummaryLine(bundle)),
          if (bundle.runId.isNotEmpty) ...<Widget>[
            const SizedBox(height: 4),
            _MutedLine('Built for run ${bundle.runId}.'),
          ],
          const SizedBox(height: 4),
          _MutedLine(
            'Source stamp: ${bundle.sourceStamp}. Commit: ${bundle.sourceCommit}. '
            'Branch: ${bundle.branch}. Dirty files: ${bundle.dirtyFiles}.',
          ),
          const SizedBox(height: 4),
          _MutedLine(
            'Mode budget: ${bundle.modeBudget} tokens. Built ${bundle.createdAt}.',
          ),
          const SizedBox(height: 4),
          _MutedLine(
            bundle.scrubFired
                ? 'Secret scrub: fired, ${bundle.scrubReplacements} replacements.'
                : 'Secret scrub: did not fire.',
          ),
          if (bundle.slices.isNotEmpty) ...<Widget>[
            const SizedBox(height: 12),
            const Text(
              'SLICES',
              style: TextStyle(
                color: AppColors.muted,
                fontSize: 11,
                fontWeight: FontWeight.w700,
                letterSpacing: 0.7,
              ),
            ),
            const SizedBox(height: 6),
            for (final PackSliceFact slice in bundle.slices)
              _MutedLine(
                'Slice ${slice.index}: ${slice.file}, ${slice.tokens} tokens, '
                '${slice.files} files, header ${slice.header}.',
              ),
          ],
          if (bundle.oversize.isNotEmpty) ...<Widget>[
            const SizedBox(height: 12),
            const Text(
              'TOO LARGE FOR ANY SLICE',
              style: TextStyle(
                color: AppColors.muted,
                fontSize: 11,
                fontWeight: FontWeight.w700,
                letterSpacing: 0.7,
              ),
            ),
            const SizedBox(height: 6),
            for (final PackOversizeFact fact in bundle.oversize)
              _MutedLine('${fact.path}, ${fact.tokens} tokens.'),
          ],
          if (bundle.packFiles.isNotEmpty) ...<Widget>[
            const SizedBox(height: 12),
            const Text(
              'PACK FILES',
              style: TextStyle(
                color: AppColors.muted,
                fontSize: 11,
                fontWeight: FontWeight.w700,
                letterSpacing: 0.7,
              ),
            ),
            const SizedBox(height: 6),
            for (final String file in bundle.packFiles) _MutedLine(file),
          ],
        ],
      ),
    );
  }
}
