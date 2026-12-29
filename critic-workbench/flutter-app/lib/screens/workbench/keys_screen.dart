import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../api/api_client.dart';
import '../../api/models.dart';
import '../../cortex_search.dart';
import '../../refresh/app_refresher.dart';
import '../../theme/app_theme.dart';
import '../../widgets/app_card.dart';
import '../../widgets/app_input.dart';
import '../../widgets/app_popup.dart';
import '../../widgets/pull_refresh.dart';
import '../../widgets/section_heading.dart';
import '../../widgets/status_chip.dart';

class KeysScreen extends StatefulWidget {
  const KeysScreen({super.key, required this.apiClient});

  final ApiClient apiClient;

  @override
  State<KeysScreen> createState() => _KeysScreenState();
}

class _KeysScreenState extends State<KeysScreen> {
  final TextEditingController _nameController = TextEditingController();
  List<ApiKeyRecord> _keys = const <ApiKeyRecord>[];
  CreatedApiKey? _createdKey;
  bool _loading = true;
  bool _creating = false;
  bool _copied = false;
  // Set when the last list load failed, so the empty state can
  // offer its Retry button; the failure itself pops up in a box.
  bool _loadFailed = false;
  String? _revokingId;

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

  // Real panel state from GET /api/panel/status, for the note
  // that separates the server-side panel key from the personal
  // keys on this page. Null until loaded, and left null on
  // failure: the note is never rendered from a guess.
  PanelStatus? _panelStatus;

  @override
  void initState() {
    super.initState();
    _loadKeys();
    _loadPanelStatus();
  }

  Future<void> _loadPanelStatus() async {
    try {
      final PanelStatus status =
          await CortexApi(widget.apiClient.tokenStore).panelStatus();
      if (mounted) {
        setState(() => _panelStatus = status);
      }
    } catch (_) {
      // No note at all beats a wrong one.
    }
  }

  @override
  void dispose() {
    _nameController.dispose();
    super.dispose();
  }

  // A load the user asked for (first load, refresh button)
  // reports its failure in a popup; a quiet reload after a create
  // or revoke keeps the list as it stands, because the action
  // itself already reported its own outcome.
  Future<void> _loadKeys({bool showLoading = true}) async {
    if (showLoading && mounted) {
      setState(() => _loading = true);
    }
    try {
      final List<ApiKeyRecord> keys = await widget.apiClient.listKeys();
      if (mounted) {
        setState(() {
          _keys = keys;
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
          showErrorPopup(context, 'API keys could not be loaded.');
        }
      }
    } finally {
      if (mounted) {
        setState(() => _loading = false);
      }
    }
  }

  Future<void> _createKey() async {
    final String name = _nameController.text.trim();
    if (_creating) {
      return;
    }
    if (name.isEmpty) {
      showErrorPopup(context, 'Give the key a name before creating it.');
      return;
    }
    setState(() {
      _creating = true;
      _copied = false;
    });
    _refreshDialogForm();
    try {
      final CreatedApiKey created = await widget.apiClient.createKey(name);
      if (!mounted) {
        return;
      }
      setState(() {
        _createdKey = created;
        _nameController.clear();
      });
      await _loadKeys(showLoading: false);
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        showErrorPopup(context, 'The API key was not created.');
      }
    } finally {
      if (mounted) {
        setState(() => _creating = false);
      }
      _refreshDialogForm();
    }
  }

  // The create form lives in a centered popup, the family rule:
  // the Keys screen stays a short list, and filling something out
  // happens in a dialog that scrolls inside itself. On success the
  // dialog closes and the created key panel takes its place at the
  // top of the screen, where the one-time plaintext has always been
  // shown. The form state stays in this state object; the dialog
  // rebuilds through _dialogFormRefresh whenever it changes.
  Future<void> _openCreateKeyDialog() async {
    await showAppPopup<void>(
      context,
      child: StatefulBuilder(
        builder: (BuildContext context, StateSetter setDialogState) {
          _dialogFormRefresh = () {
            if (context.mounted) {
              setDialogState(() {});
            }
          };
          return _CreateKeyCard(
            controller: _nameController,
            creating: _creating,
            onCreate: () async {
              await _createKey();
              if (_createdKey != null && context.mounted) {
                Navigator.of(context).pop();
              }
            },
          );
        },
      ),
    );
    _dialogFormRefresh = null;
  }

  Future<void> _copyCreatedKey() async {
    final CreatedApiKey? created = _createdKey;
    if (created == null) {
      return;
    }
    await Clipboard.setData(ClipboardData(text: created.plaintext));
    if (mounted) {
      setState(() => _copied = true);
      ScaffoldMessenger.of(context).showSnackBar(
        const SnackBar(content: Text('API key copied. Store it securely.')),
      );
    }
  }

  Future<void> _confirmRevoke(ApiKeyRecord key) async {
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
                  'Revoke this API key?',
                  style: Theme.of(dialogContext).textTheme.titleLarge,
                ),
                const SizedBox(height: 12),
                Text(
                  'Any agent or script using ${key.prefix} will stop working. This cannot be undone.',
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
                      style: ElevatedButton.styleFrom(
                        backgroundColor: AppColors.danger,
                      ),
                      child: const Text('Revoke key'),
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
      await _revokeKey(key);
    }
  }

  Future<void> _revokeKey(ApiKeyRecord key) async {
    setState(() => _revokingId = key.id);
    try {
      await widget.apiClient.revokeKey(key.id);
      await _loadKeys(showLoading: false);
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          const SnackBar(content: Text('API key revoked.')),
        );
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        showErrorPopup(context, 'The API key was not revoked.');
      }
    } finally {
      if (mounted) {
        setState(() => _revokingId = null);
      }
    }
  }

  // The pull reloads the key list quietly, then runs the app
  // update check.
  Future<void> _handlePullRefresh() {
    return AppRefresher.refreshDataThenCheck(
      () => _loadKeys(showLoading: false),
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
                      eyebrow: 'Agent access',
                      title: 'API keys',
                      body: 'Keys authenticate agents under your account and owner scope. Plaintext is shown once, at creation.',
                    ),
                  ),
                  IconButton(
                    onPressed: _loading ? null : () => _loadKeys(),
                    tooltip: 'Refresh keys',
                    icon: const Icon(Icons.refresh),
                  ),
                ],
              ),
              const SizedBox(height: 24),
              if (_panelStatus != null) ...<Widget>[
                _PanelKeysNote(status: _panelStatus!),
                const SizedBox(height: 20),
              ],
              if (_createdKey != null) ...<Widget>[
                _CreatedKeyPanel(
                  created: _createdKey!,
                  copied: _copied,
                  onCopy: _copyCreatedKey,
                  onDismiss: () => setState(() => _createdKey = null),
                ),
                const SizedBox(height: 20),
              ],
              Row(
                children: <Widget>[
                  ElevatedButton.icon(
                    onPressed: _creating ? null : _openCreateKeyDialog,
                    icon: const Icon(Icons.add),
                    label: const Text('New key'),
                  ),
                ],
              ),
              const SizedBox(height: 20),
              _buildKeyList(),
            ],
          ),
        ),
      ),
      ),
    );
  }

  Widget _buildKeyList() {
    if (_loading && _keys.isEmpty) {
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
              'Loading API keys...',
              style: TextStyle(color: AppColors.muted, fontSize: 14),
            ),
          ],
        ),
      );
    }
    if (_keys.isEmpty) {
      return AppCard(
        color: AppColors.surfaceRaised,
        padding: const EdgeInsets.symmetric(horizontal: 26, vertical: 34),
        child: Column(
          children: <Widget>[
            const Icon(
              Icons.vpn_key_outlined,
              color: AppColors.accent,
              size: 34,
            ),
            const SizedBox(height: 16),
            Text(
              'No API keys yet',
              style: Theme.of(context).textTheme.titleLarge,
            ),
            const SizedBox(height: 8),
            const Text(
              'Create a named key for an agent or script. You will see the full key once.',
              textAlign: TextAlign.center,
              style: TextStyle(color: AppColors.muted, fontSize: 14, height: 1.5),
            ),
            if (_loadFailed) ...<Widget>[
              const SizedBox(height: 18),
              OutlinedButton.icon(
                onPressed: () => _loadKeys(),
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
        for (final ApiKeyRecord key in _keys) ...<Widget>[
          _KeyCard(
            record: key,
            revoking: _revokingId == key.id,
            onRevoke: () => _confirmRevoke(key),
          ),
          if (key != _keys.last) const SizedBox(height: 14),
        ],
      ],
    );
  }
}

class _CreateKeyCard extends StatelessWidget {
  const _CreateKeyCard({
    required this.controller,
    required this.creating,
    required this.onCreate,
  });

  final TextEditingController controller;
  final bool creating;
  final VoidCallback onCreate;

  @override
  Widget build(BuildContext context) {
    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(Icons.add_circle_outline, color: AppColors.accent, size: 22),
              const SizedBox(width: 10),
              Text('Create a key', style: Theme.of(context).textTheme.titleLarge),
            ],
          ),
          const SizedBox(height: 8),
          Text(
            'Name it for the agent or job that will use it. The name is what you will recognize later.',
            style: Theme.of(context).textTheme.bodyMedium,
          ),
          const SizedBox(height: 18),
          LayoutBuilder(
            builder: (BuildContext context, BoxConstraints constraints) {
              final Widget field = TextField(
                controller: controller,
                textInputAction: TextInputAction.done,
                style: const TextStyle(color: AppColors.text, fontSize: 16),
                decoration: AppInput.decoration(
                  label: 'Key name',
                  hint: 'Example: Phone agent',
                  icon: Icons.badge_outlined,
                ),
                onSubmitted: (_) => onCreate(),
              );
              final Widget button = ElevatedButton.icon(
                onPressed: creating ? null : onCreate,
                icon: creating
                    ? const SizedBox(
                        width: 18,
                        height: 18,
                        child: CircularProgressIndicator(strokeWidth: 2.2),
                      )
                    : const Icon(Icons.vpn_key_outlined, size: 19),
                label: Text(creating ? 'Creating' : 'Create key'),
              );
              if (constraints.maxWidth < 620) {
                return Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    field,
                    const SizedBox(height: 12),
                    button,
                  ],
                );
              }
              return Row(
                children: <Widget>[
                  Expanded(child: field),
                  const SizedBox(width: 12),
                  button,
                ],
              );
            },
          ),
        ],
      ),
    );
  }
}

class _CreatedKeyPanel extends StatelessWidget {
  const _CreatedKeyPanel({
    required this.created,
    required this.copied,
    required this.onCopy,
    required this.onDismiss,
  });

  final CreatedApiKey created;
  final bool copied;
  final VoidCallback onCopy;
  final VoidCallback onDismiss;

  @override
  Widget build(BuildContext context) {
    return AppCard(
      color: AppColors.successSoft,
      borderColor: AppColors.success,
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.check_circle_outline,
                color: AppColors.success,
                size: 23,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  'New API key created',
                  style: Theme.of(context).textTheme.titleLarge,
                ),
              ),
              IconButton(
                onPressed: onDismiss,
                tooltip: 'Dismiss after saving the key',
                icon: const Icon(Icons.close, size: 20),
              ),
            ],
          ),
          const SizedBox(height: 8),
          const Text(
            'Copy this key now. It is shown once and cannot be recovered from the server. Store it in the agent credential store, never in chat or a repository.',
            style: TextStyle(color: AppColors.muted, fontSize: 14, height: 1.55),
          ),
          const SizedBox(height: 16),
          Container(
            width: double.infinity,
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 12),
            decoration: BoxDecoration(
              color: AppColors.background,
              borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
              border: Border.all(color: AppColors.borderStrong, width: 2),
            ),
            child: Row(
              children: <Widget>[
                Expanded(
                  child: SelectableText(
                    created.plaintext,
                    style: const TextStyle(
                      color: AppColors.text,
                      fontFamily: 'monospace',
                      fontSize: 14,
                      height: 1.4,
                    ),
                  ),
                ),
                IconButton(
                  onPressed: onCopy,
                  tooltip: 'Copy API key',
                  icon: Icon(
                    copied ? Icons.check : Icons.copy_outlined,
                    color: copied ? AppColors.success : AppColors.muted,
                    size: 20,
                  ),
                ),
              ],
            ),
          ),
          if (created.note.isNotEmpty) ...<Widget>[
            const SizedBox(height: 12),
            Text(
              created.note,
              style: const TextStyle(color: AppColors.muted, fontSize: 12),
            ),
          ],
          const SizedBox(height: 14),
          Align(
            alignment: Alignment.centerRight,
            child: TextButton(
              onPressed: onDismiss,
              child: const Text('I saved it'),
            ),
          ),
        ],
      ),
    );
  }
}

class _KeyCard extends StatelessWidget {
  const _KeyCard({
    required this.record,
    required this.revoking,
    required this.onRevoke,
  });

  final ApiKeyRecord record;
  final bool revoking;
  final VoidCallback onRevoke;

  @override
  Widget build(BuildContext context) {
    final String displayName = record.name.trim().isEmpty ? 'Unnamed key' : record.name;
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
                  color: record.revoked
                      ? AppColors.surfaceSoft
                      : AppColors.accentSoft,
                  borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
                  border: Border.all(
                    color: record.revoked ? AppColors.border : AppColors.accent,
                    width: 2,
                  ),
                ),
                child: Icon(
                  Icons.vpn_key_outlined,
                  color: record.revoked ? AppColors.faint : AppColors.text,
                  size: 21,
                ),
              ),
              const SizedBox(width: 13),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      displayName,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.titleMedium?.copyWith(
                            color: record.revoked
                                ? AppColors.muted
                                : AppColors.text,
                          ),
                    ),
                    const SizedBox(height: 4),
                    Text(
                      '${record.prefix}...',
                      style: const TextStyle(
                        color: AppColors.text,
                        fontFamily: 'monospace',
                        fontSize: 13,
                        fontWeight: FontWeight.w600,
                      ),
                    ),
                  ],
                ),
              ),
              const SizedBox(width: 10),
              StatusChip(
                label: record.revoked ? 'Revoked' : 'Active',
                color: record.revoked ? AppColors.danger : AppColors.success,
                backgroundColor:
                    record.revoked ? AppColors.dangerSoft : AppColors.successSoft,
                icon: record.revoked ? Icons.block_outlined : Icons.check_circle_outline,
              ),
            ],
          ),
          const SizedBox(height: 18),
          Wrap(
            spacing: 18,
            runSpacing: 12,
            children: <Widget>[
              _MetaItem(label: 'Created', value: _formatDate(record.createdAt)),
              _MetaItem(
                label: 'Last used',
                value: _formatDate(record.lastUsedAt),
              ),
              _MetaItem(label: 'Key ID', value: record.id),
            ],
          ),
          const SizedBox(height: 18),
          Align(
            alignment: Alignment.centerRight,
            child: record.revoked
                ? const Text(
                    'This key can no longer authenticate.',
                    style: TextStyle(color: AppColors.muted, fontSize: 12),
                  )
                : OutlinedButton.icon(
                    onPressed: revoking ? null : onRevoke,
                    icon: revoking
                        ? const SizedBox(
                            width: 17,
                            height: 17,
                            child: CircularProgressIndicator(strokeWidth: 2),
                          )
                        : const Icon(Icons.block_outlined, size: 18),
                    label: Text(revoking ? 'Revoking' : 'Revoke key'),
                    style: OutlinedButton.styleFrom(
                      foregroundColor: AppColors.danger,
                      side: BorderSide(
                        color: AppColors.danger.withAlpha(130),
                      ),
                      minimumSize: const Size(44, 46),
                    ),
                  ),
          ),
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

String _formatDate(DateTime? value) {
  if (value == null) {
    return 'Never';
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

// The panel note at the top of the Keys page: an empty key list
// used to read as "nothing is configured" even while the panel
// was live, because the panel's key is a different thing from
// the personal keys listed here. The note states the panel's
// real server-side state and the separation, in plain words.
class _PanelKeysNote extends StatelessWidget {
  const _PanelKeysNote({required this.status});

  final PanelStatus status;

  @override
  Widget build(BuildContext context) {
    final bool live = status.configured;
    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(20),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Icon(
            live ? Icons.bolt_outlined : Icons.cloud_off_outlined,
            color: live ? AppColors.success : AppColors.warn,
            size: 22,
          ),
          const SizedBox(width: 13),
          Expanded(
            child: Text(
              live
                  ? 'Panel: live on the server. The five critics run on a key kept on the server itself. The keys on this page are your personal API keys for agent and program access. They are separate from the panel key, and this page stays empty until you create one.'
                  : 'The panel is not configured on the server yet, so runs cannot be judged. The keys on this page are your personal API keys for agent and program access. They are separate from the panel key.',
              style: const TextStyle(
                color: AppColors.text,
                fontSize: 14,
                height: 1.55,
              ),
            ),
          ),
        ],
      ),
    );
  }
}
