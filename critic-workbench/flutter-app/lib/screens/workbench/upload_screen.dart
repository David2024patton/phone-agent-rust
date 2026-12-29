import 'dart:async';

import 'package:flutter/material.dart';

import '../../api/api_client.dart';
import '../../api/token_store.dart';
import '../../refresh/app_refresher.dart';
import '../../theme/app_theme.dart';
import '../../upload_api.dart';
import '../../upload_models.dart';
import '../../upload_picker.dart';
import '../../widgets/app_card.dart';
import '../../widgets/app_popup.dart';
import '../../widgets/dashed_border.dart';
import '../../widgets/pull_refresh.dart';
import '../../widgets/section_heading.dart';
import '../../widgets/status_chip.dart';

// The Cortex Upload tab (PLAN S12). Files picked here are sent to the
// server and held in staging, outside Cortex. Each staged item carries
// its server-stamped date, trust state, and gate status; only a full
// pass by all five critics promotes it, and v1 has no override. The
// screen never describes a file as ingested before the server reports
// it promoted.
class UploadScreen extends StatefulWidget {
  const UploadScreen({super.key, this.uploadApi});

  // The shell injects a client built over the shared session token
  // store. Constructed without one, the state falls back to building
  // its client from the persisted session token, the same seam the
  // rest of the app uses; tests can inject a client the same way.
  final UploadApi? uploadApi;

  @override
  State<UploadScreen> createState() => _UploadScreenState();
}

class _UploadScreenState extends State<UploadScreen> {
  late final UploadApi _api;
  List<StagedUpload> _uploads = const <StagedUpload>[];
  bool _loading = true;
  bool _uploading = false;
  // Set when the last list load failed, so the empty state can
  // offer its Retry button; the failure itself pops up in a box.
  bool _loadFailed = false;
  final Set<String> _submittingIds = <String>{};
  // Calm per-item notes from the last submit attempt, keyed by upload
  // id. Today this carries only the panel-offline note: the submit was
  // refused with a 503 because no MiMo key is configured, so nothing
  // was judged and the item simply stays staged.
  final Map<String, String> _submitNotes = <String, String>{};
  Timer? _pollTimer;

  // While the upload popup is open, this rebuilds it whenever the
  // upload state held here changes: the popup is a separate route,
  // so this state's setState alone never reaches it.
  VoidCallback? _dialogFormRefresh;

  void _refreshDialogForm() {
    final VoidCallback? refresh = _dialogFormRefresh;
    if (refresh != null) {
      refresh();
    }
  }

  static const String _panelOfflineNote =
      'The critic panel is offline (no MiMo key on the server yet), so nothing was judged. Your upload stays staged.';

  @override
  void initState() {
    super.initState();
    _api = widget.uploadApi ?? UploadApi(TokenStore());
    _loadUploads();
  }

  @override
  void dispose() {
    _pollTimer?.cancel();
    super.dispose();
  }

  Future<void> _loadUploads({bool showLoading = true}) async {
    if (showLoading && mounted) {
      setState(() => _loading = true);
    }
    try {
      final List<StagedUpload> uploads = await _api.listUploads();
      if (mounted) {
        setState(() {
          _uploads = uploads;
          _loadFailed = false;
          // A submit note only lives while its item is still staged;
          // once the server reports the item moved on (or it is gone),
          // the note has nothing true left to say.
          _submitNotes.removeWhere(
            (String id, String note) => !uploads.any(
              (StagedUpload upload) =>
                  upload.id == id && upload.status == UploadStatus.staged,
            ),
          );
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
          showErrorPopup(context, 'Staged uploads could not be loaded.');
        }
      }
    } finally {
      if (mounted) {
        setState(() => _loading = false);
        _syncPolling();
      }
    }
  }

  // While any item is with the panel, refresh on a timer so the verdict
  // lands on screen without the user poking at it. Polling stops as soon
  // as nothing is running.
  void _syncPolling() {
    final bool gateRunning = _uploads.any(
      (StagedUpload upload) => upload.status == UploadStatus.gateRunning,
    );
    if (gateRunning && _pollTimer == null) {
      _pollTimer = Timer.periodic(const Duration(seconds: 4), (_) {
        if (mounted) {
          _loadUploads(showLoading: false);
        }
      });
    } else if (!gateRunning && _pollTimer != null) {
      _pollTimer!.cancel();
      _pollTimer = null;
    }
  }

  // Staging files happens in a centered popup, the family rule:
  // the Upload screen stays a short status list, and the drop zone
  // with its Choose files button opens as a dialog that scrolls
  // inside itself. Picking runs the browser's own file picker from
  // inside the popup; a cancelled picker simply leaves the popup
  // open, a failure pops up in an error box over the popup, and
  // success closes the popup onto the refreshed staged list with
  // the usual snackbar. The upload state stays in this state
  // object; the popup rebuilds through _dialogFormRefresh whenever
  // it changes.
  Future<void> _openUploadPopup() async {
    await showAppPopup<void>(
      context,
      child: StatefulBuilder(
        builder: (BuildContext context, StateSetter setDialogState) {
          _dialogFormRefresh = () {
            if (context.mounted) {
              setDialogState(() {});
            }
          };
          return AppCard(
            color: AppColors.surfaceRaised,
            padding: const EdgeInsets.all(22),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: <Widget>[
                _DropZone(
                  onChoose: () => _chooseFiles(context),
                  uploading: _uploading,
                ),
              ],
            ),
          );
        },
      ),
    );
    _dialogFormRefresh = null;
  }

  Future<void> _chooseFiles(BuildContext dialogContext) async {
    if (_uploading) {
      return;
    }
    final List<PickedUploadFile> picked;
    try {
      picked = await pickUploadFiles();
    } catch (_) {
      if (mounted) {
        showErrorPopup(
          context,
          'The selected files could not be read in this browser. Nothing was uploaded.',
        );
      }
      return;
    }
    if (picked.isEmpty || !mounted) {
      return;
    }
    setState(() => _uploading = true);
    _refreshDialogForm();
    try {
      await _api.uploadFiles(picked);
      if (!mounted) {
        return;
      }
      if (dialogContext.mounted) {
        Navigator.of(dialogContext).pop();
      }
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: Text(
            picked.length == 1
                ? '1 file staged for the gate. It is not in Cortex.'
                : '${picked.length} files staged for the gate. They are not in Cortex.',
          ),
        ),
      );
      await _loadUploads(showLoading: false);
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        showErrorPopup(
          context,
          'The files were not uploaded. Nothing was staged.',
        );
      }
    } finally {
      if (mounted) {
        setState(() => _uploading = false);
      }
      _refreshDialogForm();
    }
  }

  // Sending a staged item to the gate is the one consequential
  // action on this screen, so it confirms first, in the same
  // dialog shape the Keys screen uses for revoke.
  Future<void> _confirmSubmit(StagedUpload upload) async {
    final bool? confirmed = await showAppPopup<bool>(
      context,
      child: Builder(
        builder: (BuildContext dialogContext) {
          return AppCard(
            color: AppColors.surfaceRaised,
            child: Column(
              mainAxisSize: MainAxisSize.min,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Text(
                  'Send to the gate?',
                  style: Theme.of(dialogContext).textTheme.titleLarge,
                ),
                const SizedBox(height: 12),
                Text(
                  '${upload.filename.trim().isEmpty ? 'Unnamed file' : upload.filename} will be judged by all five critics. It enters Cortex only if every critic passes it.',
                  style: Theme.of(dialogContext).textTheme.bodyMedium,
                ),
                const SizedBox(height: 24),
                Row(
                  mainAxisAlignment: MainAxisAlignment.end,
                  children: <Widget>[
                    TextButton(
                      onPressed: () => Navigator.of(dialogContext).pop(false),
                      child: const Text('Cancel'),
                    ),
                    const SizedBox(width: 8),
                    ElevatedButton(
                      onPressed: () => Navigator.of(dialogContext).pop(true),
                      child: const Text('Send to the gate'),
                    ),
                  ],
                ),
              ],
            ),
          );
        },
      ),
    );
    if (confirmed == true && mounted) {
      await _submitUpload(upload);
    }
  }

  Future<void> _submitUpload(StagedUpload upload) async {
    if (_submittingIds.contains(upload.id)) {
      return;
    }
    setState(() {
      _submittingIds.add(upload.id);
      _submitNotes.remove(upload.id);
    });
    try {
      await _api.submitUpload(upload.id);
      await _loadUploads(showLoading: false);
    } on ApiException catch (error) {
      if (!mounted) {
        return;
      }
      if (error.statusCode == 503) {
        // The panel is offline (no MiMo key on the server yet). The
        // server held the upload in staging and judged nothing, so
        // this is not a failure and gets no error banner: refresh so
        // the item shows its true staged state, and explain calmly
        // on the item itself.
        setState(() => _submitNotes[upload.id] = _panelOfflineNote);
        await _loadUploads(showLoading: false);
      } else {
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        showErrorPopup(context, 'The upload was not sent to the gate.');
      }
    } finally {
      if (mounted) {
        setState(() => _submittingIds.remove(upload.id));
      }
    }
  }

  // The pull reloads the staged list quietly, then runs the app
  // update check.
  Future<void> _handlePullRefresh() {
    return AppRefresher.refreshDataThenCheck(
      () => _loadUploads(showLoading: false),
    );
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
                      eyebrow: 'Panel gated ingest',
                      title: 'Cortex Upload',
                      body: 'Stage documents here for inspection. Staging holds them outside Cortex until the panel passes them.',
                    ),
                  ),
                  IconButton(
                    onPressed: _loading ? null : () => _loadUploads(),
                    tooltip: 'Refresh staged uploads',
                    icon: const Icon(Icons.refresh),
                  ),
                ],
              ),
              const SizedBox(height: 24),
              const _GateBanner(),
              const SizedBox(height: 20),
              Row(
                children: <Widget>[
                  ElevatedButton.icon(
                    onPressed: _uploading ? null : _openUploadPopup,
                    icon: const Icon(Icons.cloud_upload_outlined),
                    label: const Text('Upload files'),
                  ),
                ],
              ),
              const SizedBox(height: 28),
              Text(
                'Staged uploads',
                style: Theme.of(context).textTheme.titleLarge,
              ),
              const SizedBox(height: 6),
              Text(
                _uploads.isEmpty
                    ? 'Server state for everything you stage. Only promoted items are in Cortex.'
                    : 'Dates and trust states are stamped by the server. Only promoted items are in Cortex.',
                style: Theme.of(context).textTheme.bodyMedium,
              ),
              const SizedBox(height: 16),
              _buildUploadList(),
              const SizedBox(height: 28),
              const _GateLegend(),
            ],
          ),
        ),
      ),
      ),
    );
  }

  Widget _buildUploadList() {
    if (_loading && _uploads.isEmpty) {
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
              'Loading staged uploads...',
              style: TextStyle(color: AppColors.muted, fontSize: 14),
            ),
          ],
        ),
      );
    }
    if (_uploads.isEmpty) {
      return AppCard(
        color: AppColors.surfaceRaised,
        padding: const EdgeInsets.symmetric(horizontal: 26, vertical: 34),
        child: Column(
          children: <Widget>[
            const Icon(
              Icons.inbox_outlined,
              color: AppColors.accent,
              size: 34,
            ),
            const SizedBox(height: 16),
            Text(
              'Nothing staged yet',
              style: Theme.of(context).textTheme.titleLarge,
            ),
            const SizedBox(height: 8),
            const Text(
              'Use Upload files above to stage them on the server. Staged files wait outside Cortex until all five critics pass them.',
              textAlign: TextAlign.center,
              style: TextStyle(
                color: AppColors.muted,
                fontSize: 14,
                height: 1.5,
              ),
            ),
            if (_loadFailed) ...<Widget>[
              const SizedBox(height: 18),
              OutlinedButton.icon(
                onPressed: () => _loadUploads(),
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
        for (final StagedUpload upload in _uploads) ...<Widget>[
          _UploadCard(
            upload: upload,
            submitting: _submittingIds.contains(upload.id),
            submitNote: _submitNotes[upload.id],
            onSubmit: () => _confirmSubmit(upload),
          ),
          if (upload != _uploads.last) const SizedBox(height: 14),
        ],
      ],
    );
  }
}

class _GateBanner extends StatelessWidget {
  const _GateBanner();

  @override
  Widget build(BuildContext context) {
    return const AppCard(
      color: AppColors.successSoft,
      borderColor: AppColors.success,
      padding: EdgeInsets.all(20),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Icon(Icons.shield_outlined, color: AppColors.success, size: 27),
          SizedBox(width: 14),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Text(
                  'Nothing enters Cortex until all five critics pass it',
                  style: TextStyle(
                    color: AppColors.text,
                    fontSize: 16,
                    fontWeight: FontWeight.w700,
                  ),
                ),
                SizedBox(height: 6),
                Text(
                  'Uploading is staging, not ingestion. A blocked item stays outside Cortex with its findings attached.',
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
      ),
    );
  }
}

class _DropZone extends StatelessWidget {
  const _DropZone({required this.onChoose, required this.uploading});

  final VoidCallback onChoose;
  final bool uploading;

  @override
  Widget build(BuildContext context) {
    return DashedBorder(
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 34),
        child: Column(
          children: <Widget>[
            Container(
              width: 62,
              height: 62,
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
                Icons.cloud_upload_outlined,
                color: AppColors.text,
                size: 30,
              ),
            ),
            const SizedBox(height: 18),
            Text(
              'Stage documents for the panel',
              textAlign: TextAlign.center,
              style: Theme.of(context).textTheme.titleLarge,
            ),
            const SizedBox(height: 8),
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 620),
              child: Text(
                'Selected files are sent to the server and held in staging, outside Cortex. A file only enters Cortex after all five critics pass it and the item below shows as promoted.',
                textAlign: TextAlign.center,
                style: TextStyle(
                  color: AppColors.muted,
                  fontSize: 14,
                  height: 1.55,
                ),
              ),
            ),
            const SizedBox(height: 22),
            ElevatedButton.icon(
              onPressed: uploading ? null : onChoose,
              icon: uploading
                  ? const SizedBox(
                      width: 18,
                      height: 18,
                      child: CircularProgressIndicator(strokeWidth: 2.2),
                    )
                  : const Icon(Icons.folder_open_outlined, size: 19),
              label: Text(uploading ? 'Uploading' : 'Choose files'),
            ),
            const SizedBox(height: 13),
            StatusChip(
              label: uploading
                  ? 'Sending files to staging'
                  : 'Server staging, outside Cortex',
              color: uploading ? AppColors.accentText : AppColors.muted,
              backgroundColor:
                  uploading ? AppColors.accentSoft : AppColors.surfaceRaised,
              icon: uploading
                  ? Icons.cloud_upload_outlined
                  : Icons.inbox_outlined,
            ),
          ],
        ),
      ),
    );
  }
}

class _UploadCard extends StatelessWidget {
  const _UploadCard({
    required this.upload,
    required this.submitting,
    required this.onSubmit,
    this.submitNote,
  });

  final StagedUpload upload;
  final bool submitting;
  final VoidCallback onSubmit;

  // A calm inline explanation from the last submit attempt (today:
  // the panel-offline note), shown with the item rather than as a
  // page-level error. Null when there is nothing to explain.
  final String? submitNote;

  @override
  Widget build(BuildContext context) {
    final String displayName =
        upload.filename.trim().isEmpty ? 'Unnamed file' : upload.filename;
    return AppCard(
      padding: const EdgeInsets.all(20),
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
                  borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
                  border: Border.all(color: AppColors.accent, width: 2),
                ),
                child: const Icon(
                  Icons.description_outlined,
                  color: AppColors.text,
                  size: 21,
                ),
              ),
              const SizedBox(width: 13),
              Expanded(
                child: Padding(
                  padding: const EdgeInsets.only(top: 2),
                  child: Text(
                    displayName,
                    maxLines: 2,
                    overflow: TextOverflow.ellipsis,
                    style: Theme.of(context).textTheme.titleMedium,
                  ),
                ),
              ),
              const SizedBox(width: 10),
              _statusChip(upload),
            ],
          ),
          const SizedBox(height: 18),
          Wrap(
            spacing: 18,
            runSpacing: 12,
            children: <Widget>[
              _MetaItem(
                label: 'Staged on (server, ET)',
                value: upload.ingestDateEt.isEmpty
                    ? 'Not stamped'
                    : upload.ingestDateEt,
              ),
              _MetaItem(label: 'Trust', value: upload.trustLabel),
              _MetaItem(
                label: 'Findings',
                value: upload.findingCounts.isEmpty
                    ? 'None recorded'
                    : '${upload.findingsTotal} total',
              ),
            ],
          ),
          if (upload.findingCounts.isNotEmpty) ...<Widget>[
            const SizedBox(height: 14),
            _FindingCounts(upload: upload),
          ],
          if (upload.errors.isNotEmpty) ...<Widget>[
            const SizedBox(height: 14),
            _ErrorList(errors: upload.errors),
          ],
          if (submitNote != null) ...<Widget>[
            const SizedBox(height: 14),
            _SubmitNote(message: submitNote!),
          ],
          ..._statusSection(context),
        ],
      ),
    );
  }

  List<Widget> _statusSection(BuildContext context) {
    switch (upload.status) {
      case UploadStatus.staged:
        return <Widget>[
          const SizedBox(height: 18),
          const Text(
            'Waiting outside Cortex. Send it to the gate when you are ready for the panel to inspect it.',
            style: TextStyle(color: AppColors.muted, fontSize: 14, height: 1.5),
          ),
          const SizedBox(height: 14),
          Align(
            alignment: Alignment.centerRight,
            child: ElevatedButton.icon(
              onPressed: submitting ? null : onSubmit,
              icon: submitting
                  ? const SizedBox(
                      width: 18,
                      height: 18,
                      child: CircularProgressIndicator(strokeWidth: 2.2),
                    )
                  : const Icon(Icons.fact_check_outlined, size: 19),
              label: Text(submitting ? 'Sending' : 'Send to the gate'),
            ),
          ),
        ];
      case UploadStatus.gateRunning:
        return <Widget>[
          const SizedBox(height: 18),
          const Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              SizedBox(
                width: 18,
                height: 18,
                child: CircularProgressIndicator(strokeWidth: 2.2),
              ),
              SizedBox(width: 10),
              Expanded(
                child: Text(
                  'The five critics are inspecting this upload. This list refreshes on its own while the gate runs.',
                  style: TextStyle(
                    color: AppColors.muted,
                    fontSize: 14,
                    height: 1.5,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 14),
          Align(
            alignment: Alignment.centerRight,
            child: OutlinedButton.icon(
              onPressed: null,
              icon: const Icon(Icons.radar_outlined, size: 18),
              label: const Text('Gate running'),
            ),
          ),
        ];
      case UploadStatus.blocked:
        return <Widget>[
          const SizedBox(height: 18),
          const Text(
            'Blocked by the gate. This upload stays out of Cortex with its findings attached, and there is no override in v1.',
            style: TextStyle(
              color: AppColors.danger,
              fontSize: 14,
              fontWeight: FontWeight.w600,
              height: 1.5,
            ),
          ),
          const SizedBox(height: 10),
          const Align(
            alignment: Alignment.centerRight,
            child: Text(
              'Stays staged outside Cortex.',
              style: TextStyle(color: AppColors.muted, fontSize: 12),
            ),
          ),
        ];
      case UploadStatus.promoted:
        return <Widget>[
          const SizedBox(height: 18),
          const Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Icon(
                Icons.check_circle_outline,
                color: AppColors.success,
                size: 19,
              ),
              SizedBox(width: 9),
              Expanded(
                child: Text(
                  'Passed all five critics and promoted into Cortex with its tags attached.',
                  style: TextStyle(
                    color: AppColors.text,
                    fontSize: 14,
                    height: 1.5,
                  ),
                ),
              ),
            ],
          ),
        ];
      case UploadStatus.unknown:
        return <Widget>[
          const SizedBox(height: 18),
          const Text(
            'The server reported a state this build does not recognize. It is shown exactly as sent, and nothing is assumed about whether this file is in Cortex.',
            style: TextStyle(color: AppColors.muted, fontSize: 14, height: 1.5),
          ),
        ];
    }
  }
}

StatusChip _statusChip(StagedUpload upload) {
  switch (upload.status) {
    case UploadStatus.staged:
      return const StatusChip(
        label: 'Staged',
        color: AppColors.warn,
        backgroundColor: AppColors.warnSoft,
        icon: Icons.inbox_outlined,
      );
    case UploadStatus.gateRunning:
      return const StatusChip(
        label: 'Gate running',
        color: AppColors.accentText,
        backgroundColor: AppColors.accentSoft,
        icon: Icons.radar_outlined,
      );
    case UploadStatus.blocked:
      return const StatusChip(
        label: 'Blocked',
        color: AppColors.danger,
        backgroundColor: AppColors.dangerSoft,
        icon: Icons.block_outlined,
      );
    case UploadStatus.promoted:
      return const StatusChip(
        label: 'In Cortex',
        color: AppColors.success,
        backgroundColor: AppColors.successSoft,
        icon: Icons.check_circle_outline,
      );
    case UploadStatus.unknown:
      return StatusChip(
        label: upload.statusLabel,
        color: AppColors.muted,
        backgroundColor: AppColors.surfaceRaised,
        icon: Icons.help_outline,
      );
  }
}

// A calm inline note on one staged item: informational, not an
// error. Warn-tinted so it reads as "held, not judged" and never as
// the danger styling a real failure gets.
class _SubmitNote extends StatelessWidget {
  const _SubmitNote({required this.message});

  final String message;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: AppColors.warnSoft,
        borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
        border: Border.all(color: AppColors.warn.withAlpha(90), width: 2),
      ),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          const Icon(Icons.info_outline, color: AppColors.warn, size: 16),
          const SizedBox(width: 8),
          Expanded(
            child: Text(
              message,
              style: const TextStyle(
                color: AppColors.text,
                fontSize: 13,
                height: 1.4,
              ),
            ),
          ),
        ],
      ),
    );
  }
}

class _FindingCounts extends StatelessWidget {
  const _FindingCounts({required this.upload});

  final StagedUpload upload;

  @override
  Widget build(BuildContext context) {
    final List<MapEntry<String, int>> entries =
        upload.findingCounts.entries.toList(growable: false)
          ..sort(
            (MapEntry<String, int> a, MapEntry<String, int> b) =>
                a.key.compareTo(b.key),
          );
    final bool blocked = upload.status == UploadStatus.blocked;
    return Wrap(
      spacing: 8,
      runSpacing: 8,
      children: <Widget>[
        for (final MapEntry<String, int> entry in entries)
          StatusChip(
            label: '${entry.key}: ${entry.value}',
            color: blocked ? AppColors.danger : AppColors.muted,
            backgroundColor:
                blocked ? AppColors.dangerSoft : AppColors.surfaceRaised,
          ),
      ],
    );
  }
}

class _ErrorList extends StatelessWidget {
  const _ErrorList({required this.errors});

  final List<String> errors;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.all(12),
      decoration: BoxDecoration(
        color: AppColors.dangerSoft,
        borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
        border: Border.all(color: AppColors.danger.withAlpha(90), width: 2),
      ),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          for (final String error in errors) ...<Widget>[
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                const Icon(
                  Icons.error_outline,
                  color: AppColors.danger,
                  size: 16,
                ),
                const SizedBox(width: 8),
                Expanded(
                  child: Text(
                    error,
                    style: const TextStyle(
                      color: AppColors.text,
                      fontSize: 13,
                      height: 1.4,
                    ),
                  ),
                ),
              ],
            ),
            if (error != errors.last) const SizedBox(height: 8),
          ],
        ],
      ),
    );
  }
}

class _MetaItem extends StatelessWidget {
  const _MetaItem({required this.label, required this.value});

  final String label;
  final String value;

  @override
  Widget build(BuildContext context) {
    return SizedBox(
      width: 178,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            label.toUpperCase(),
            style: const TextStyle(
              color: AppColors.muted,
              fontSize: 11,
              fontWeight: FontWeight.w700,
              letterSpacing: 0.7,
            ),
          ),
          const SizedBox(height: 4),
          Text(
            value,
            maxLines: 2,
            overflow: TextOverflow.ellipsis,
            style: const TextStyle(
              color: AppColors.muted,
              fontSize: 12.5,
              height: 1.35,
            ),
          ),
        ],
      ),
    );
  }
}

class _GateLegend extends StatelessWidget {
  const _GateLegend();

  @override
  Widget build(BuildContext context) {
    const List<_GateState> states = <_GateState>[
      _GateState(
        icon: Icons.inbox_outlined,
        title: 'Staged',
        body: 'Material is held outside Cortex while it waits for inspection.',
        color: AppColors.muted,
        background: AppColors.surfaceRaised,
      ),
      _GateState(
        icon: Icons.radar_outlined,
        title: 'Panel running',
        body: 'All five critics inspect the staged material and its evidence.',
        color: AppColors.accent,
        background: AppColors.accentSoft,
      ),
      _GateState(
        icon: Icons.check_circle_outline,
        title: 'Passed and ingested',
        body: 'A full pass promotes tagged chunks into Cortex.',
        color: AppColors.success,
        background: AppColors.successSoft,
      ),
      _GateState(
        icon: Icons.block_outlined,
        title: 'Blocked with findings',
        body: 'Failed material stays staged, visible, and outside Cortex.',
        color: AppColors.danger,
        background: AppColors.dangerSoft,
      ),
    ];
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        const SectionHeading(
          eyebrow: 'Gate states',
          title: 'Every item has a visible state',
        ),
        const SizedBox(height: 18),
        LayoutBuilder(
          builder: (BuildContext context, BoxConstraints constraints) {
            final int columns = constraints.maxWidth >= 840 ? 4 : 2;
            final double itemWidth =
                (constraints.maxWidth - ((columns - 1) * 14)) / columns;
            return Wrap(
              spacing: 14,
              runSpacing: 14,
              children: states
                  .map(
                    (_GateState state) => SizedBox(
                      width: itemWidth,
                      child: AppCard(
                        padding: const EdgeInsets.all(18),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: <Widget>[
                            Container(
                              width: 40,
                              height: 40,
                              decoration: BoxDecoration(
                                color: state.background,
                                borderRadius: BorderRadius.circular(
                                  AppGeometry.panelRadius,
                                ),
                                border: Border.all(color: state.color, width: 2),
                              ),
                              child: Icon(
                                state.icon,
                                color: state.color,
                                size: 21,
                              ),
                            ),
                            const SizedBox(height: 15),
                            Text(
                              state.title,
                              style: Theme.of(context).textTheme.titleMedium,
                            ),
                            const SizedBox(height: 7),
                            Text(
                              state.body,
                              style: Theme.of(context).textTheme.bodyMedium,
                            ),
                          ],
                        ),
                      ),
                    ),
                  )
                  .toList(growable: false),
            );
          },
        ),
      ],
    );
  }
}

class _GateState {
  const _GateState({
    required this.icon,
    required this.title,
    required this.body,
    required this.color,
    required this.background,
  });

  final IconData icon;
  final String title;
  final String body;
  final Color color;
  final Color background;
}
