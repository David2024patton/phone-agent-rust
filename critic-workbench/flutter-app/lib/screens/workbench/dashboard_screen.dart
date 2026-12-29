import 'dart:convert';
import 'dart:typed_data';

import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;

import '../../api/api_client.dart';
import '../../api/models.dart';
import '../../api/token_store.dart';
import '../../engine_rules.dart';
import '../../judge_route.dart';
import '../../provider_settings.dart';
import '../../result_email_recipients.dart';
import '../../refresh/app_refresher.dart';
import '../../upload_picker.dart';
import '../../theme/app_theme.dart';
import '../../widgets/app_card.dart';
import '../../widgets/app_input.dart';
import '../../widgets/app_popup.dart';
import '../../widgets/pull_refresh.dart';
import '../../widgets/section_heading.dart';
import '../../widgets/stat_card.dart';
import '../../widgets/status_chip.dart';

part 'dashboard/models.dart';
part 'dashboard/values.dart';
part 'dashboard/widgets.dart';
part 'dashboard/state_engine.dart';
part 'dashboard/state_judge.dart';
part 'dashboard/state_recipients.dart';
part 'dashboard/state_provider.dart';
part 'dashboard/state_profile.dart';
part 'dashboard/state_keys.dart';

// Dashboard API: models and a small client for the account endpoints
// (/api/dashboard, /api/me, /api/me/avatar, /api/me/github,
// /api/me/provider, /api/settings/mimo). It mirrors RunsApiClient on purpose: same
// Uri.base resolution, same Bearer token from the shared TokenStore,
// same ApiException type and error wording, tolerant key parsing with
// fallback spellings, so the tab behaves like the rest of the shell.

class DashboardScreen extends StatefulWidget {
  const DashboardScreen({
    super.key,
    required this.dashboardApi,
    required this.profile,
  });

  final DashboardApi dashboardApi;
  final UserProfile profile;

  @override
  State<DashboardScreen> createState() => _DashboardScreenState();
}

class _DashboardScreenState extends State<DashboardScreen>
    with
        _DashboardProfile,
        _DashboardKeys,
        _DashboardProvider,
        _DashboardJudge,
        _DashboardRecipients,
        _DashboardEngine {
  DashboardData? _data;

  bool _loading = true;

  // While one of the edit popups is open, this rebuilds it
  // whenever the form state held here changes: a popup is a
  // separate route, so this state's setState alone never
  // reaches it.
  // The last dashboard load failed; the failure itself pops up
  // in a box, and this flag drives the standing retry row shown
  // when no data is on screen.
  bool _loadFailed = false;

  VoidCallback? _dialogFormRefresh;

  void _refreshDialogForm() {
    final VoidCallback? refresh = _dialogFormRefresh;
    if (refresh != null) {
      refresh();
    }
  }

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _nameController.dispose();
    _mimoController.dispose();
    _githubController.dispose();
    _providerBaseUrlController.dispose();
    _providerModelController.dispose();
    _providerKeyController.dispose();
    _providerSearchController.dispose();
    _resultRecipientsController.dispose();
    super.dispose();
  }

  // The role the dashboard acts on. A privileged session role
  // wins: that is the auth role the server itself gates its admin
  // endpoints on, while the profile's site role can read member
  // for an account the server still treats as owner or admin.
  // Since 2026-11-04 the dashboard payload carries the site role;
  // without this precedence the Settings card would vanish for
  // exactly the accounts allowed to use it.
  String get _role {
    final String session = widget.profile.role;
    if (isPrivilegedRole(session)) {
      return session;
    }
    final String fromData = _data?.role ?? '';
    return fromData.isNotEmpty ? fromData : session;
  }

  bool get _privileged => isPrivilegedRole(_role);

  String get _displayName {
    final String fromData = _data?.name ?? '';
    return fromData;
  }

  String get _displayEmail {
    final String fromData = _data?.email ?? '';
    return fromData.isNotEmpty ? fromData : widget.profile.email;
  }

  Color get _userColor {
    return parseHexColor(_selectedColorHex) ?? AppColors.accent;
  }

  Future<void> _load() async {
    if (mounted) {
      setState(() => _loading = true);
    }
    try {
      final DashboardData data = await widget.dashboardApi.fetchDashboard();
      final Uint8List? avatar = await widget.dashboardApi.fetchAvatar();
      if (!mounted) {
        return;
      }
      setState(() {
        _data = data;
        _avatarBytes = avatar;
        _loadFailed = false;
        _selectedColorHex = data.colorHex;
        if (_nameController.text.isEmpty) {
          _nameController.text = data.name;
        }
      });
      if (_privileged) {
        _loadSecretStatuses();
      }
    } on ApiException catch (error) {
      if (mounted) {
        setState(() => _loadFailed = true);
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        setState(() => _loadFailed = true);
        showErrorPopup(context, 'Your dashboard could not be loaded.');
      }
    } finally {
      if (mounted) {
        setState(() => _loading = false);
      }
    }
  }

  Future<void> _loadSecretStatuses() async {
    try {
      final bool mimo = await widget.dashboardApi.fetchSecretStatus('/api/settings/mimo');
      if (mounted) {
        setState(() => _mimoSet = mimo);
      }
    } catch (_) {
      if (mounted) {
        setState(() => _mimoSet = null);
      }
    }
    try {
      final bool github = await widget.dashboardApi.fetchSecretStatus('/api/me/github');
      if (mounted) {
        setState(() => _githubSet = github);
      }
    } catch (_) {
      if (mounted) {
        setState(() => _githubSet = null);
      }
    }
    try {
      final Map<String, dynamic> mail = await widget.dashboardApi.fetchMailStatus();
      if (mounted) {
        setState(() {
          _mailStatus = mail;
          _mailStatusFailed = false;
        });
      }
    } catch (_) {
      if (mounted) {
        setState(() {
          _mailStatus = null;
          _mailStatusFailed = true;
        });
      }
    }
    await _refreshProviderSettings();
    await _refreshJudgeRoute();
    await _refreshResultRecipients();
    await _refreshEngineRules();
    await _refreshEngineROI();
  }

  // The dashboard's edit forms live in centered popups, the
  // family rule: the cards stay short summaries with a status and
  // one button, and filling something out happens in a dialog that
  // scrolls inside itself. The form state stays in this state
  // object; a popup rebuilds through _dialogFormRefresh whenever
  // it changes. Saving closes the popup and the confirmation
  // message stays readable on the card behind it; a failure keeps
  // the popup open with the error inside.
  Future<void> _openFormPopup(Widget Function(BuildContext) content) async {
    await showAppPopup<void>(
      context,
      child: StatefulBuilder(
        builder: (BuildContext dialogContext, StateSetter setDialogState) {
          _dialogFormRefresh = () {
            if (dialogContext.mounted) {
              setDialogState(() {});
            }
          };
          return AppCard(
            color: AppColors.surfaceRaised,
            padding: const EdgeInsets.all(22),
            child: content(dialogContext),
          );
        },
      ),
    );
    _dialogFormRefresh = null;
  }

  // The pull reloads the dashboard data, then runs the app
  // update check. Form fields keep their text: the reload only
  // fills the name in while it is still empty.
  Future<void> _handlePullRefresh() {
    return AppRefresher.refreshDataThenCheck(_load);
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
                      eyebrow: 'Your account',
                      title: 'Dashboard',
                      body: 'Your profile, the websites on your account, and a full history of what happened, newest first.',
                    ),
                  ),
                  IconButton(
                    onPressed: _loading ? null : _load,
                    tooltip: 'Refresh dashboard',
                    icon: const Icon(Icons.refresh),
                  ),
                ],
              ),
              const SizedBox(height: 24),
              if (_loading && _data == null)
                const Padding(
                  padding: EdgeInsets.symmetric(vertical: 48),
                  child: Center(child: CircularProgressIndicator()),
                )
              else if (_loadFailed && _data == null) ...<Widget>[
                const Text(
                  'Your dashboard could not be loaded.',
                  style: TextStyle(color: AppColors.muted, fontSize: 14),
                ),
                const SizedBox(height: 16),
                OutlinedButton.icon(
                  onPressed: _load,
                  icon: const Icon(Icons.refresh, size: 18),
                  label: const Text('Try again'),
                ),
              ] else ...<Widget>[
                if (_data != null) ...<Widget>[
                  _buildStatGrid(_data!),
                  const SizedBox(height: 20),
                ],
                _buildProfileCard(),
                const SizedBox(height: 20),
                _buildWebsitesCard(),
                const SizedBox(height: 20),
                _buildHistoryCard(),
                if (_privileged) ...<Widget>[
                  const SizedBox(height: 20),
                  _buildSettingsCard(),
                ],
              ],
            ],
          ),
        ),
      ),
      ),
    );
  }

  // The account at a glance, from the dashboard payload alone:
  // websites used against the plan limit, and the run and upload
  // totals the payload already carries per website, summed here.
  // No extra calls: the grid is a view of the one response.
  Widget _buildStatGrid(DashboardData data) {
    final int totalRuns = data.websites.fold<int>(
      0,
      (int sum, WebsiteEntry site) => sum + site.runs,
    );
    final int totalUploads = data.websites.fold<int>(
      0,
      (int sum, WebsiteEntry site) => sum + site.uploads,
    );
    final String websitesSub;
    if (data.usageUnlimited) {
      websitesSub = 'Unlimited websites';
    } else if (data.usageLimit != null) {
      websitesSub = 'of ${data.usageLimit} on your plan';
    } else {
      websitesSub = 'Websites tracked';
    }
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final double width = constraints.maxWidth;
        final int columns = width >= 700 ? 3 : (width >= 380 ? 2 : 1);
        final double itemWidth = (width - (columns - 1) * 16) / columns;
        return Wrap(
          spacing: 16,
          runSpacing: 16,
          children: <Widget>[
            SizedBox(
              width: itemWidth,
              child: StatCard(
                label: 'Websites',
                value: '${data.usageUsed ?? data.websites.length}',
                sublabel: websitesSub,
              ),
            ),
            SizedBox(
              width: itemWidth,
              child: StatCard(
                label: 'Total runs',
                value: '$totalRuns',
                sublabel: 'Critic runs recorded',
              ),
            ),
            SizedBox(
              width: itemWidth,
              child: StatCard(
                label: 'Uploads',
                value: '$totalUploads',
                sublabel: 'Files sent to the gate',
              ),
            ),
          ],
        );
      },
    );
  }


  Widget _buildWebsitesCard() {
    final DashboardData? data = _data;
    final List<WebsiteEntry> websites = data?.websites ?? const <WebsiteEntry>[];
    final String usageLine;
    if (data != null && data.usageUnlimited) {
      usageLine = 'Unlimited websites';
    } else if (data != null && data.usageLimit != null) {
      usageLine = '${data.usageUsed ?? websites.length} of ${data.usageLimit} websites used';
    } else {
      usageLine = '${websites.length} websites tracked';
    }
    return AppCard(
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(Icons.language_outlined, color: AppColors.accentText, size: 20),
              const SizedBox(width: 10),
              Text('My websites', style: Theme.of(context).textTheme.titleMedium),
            ],
          ),
          const SizedBox(height: 8),
          Text(
            usageLine,
            style: const TextStyle(
              color: AppColors.accentText,
              fontSize: 14,
              fontWeight: FontWeight.w700,
            ),
          ),
          const SizedBox(height: 16),
          if (websites.isEmpty)
            const Text(
              'No websites yet. Websites you run or upload for appear here automatically.',
              style: TextStyle(color: AppColors.muted, fontSize: 14, height: 1.5),
            )
          else
            for (int i = 0; i < websites.length; i++) ...<Widget>[
              _WebsiteRow(entry: websites[i]),
              if (i != websites.length - 1) const Divider(height: 22),
            ],
        ],
      ),
    );
  }

  Widget _buildHistoryCard() {
    final List<ActivityEntry> activity = _data?.activity ?? const <ActivityEntry>[];
    return AppCard(
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(Icons.history_outlined, color: AppColors.accentText, size: 20),
              const SizedBox(width: 10),
              Text('History', style: Theme.of(context).textTheme.titleMedium),
            ],
          ),
          const SizedBox(height: 16),
          if (activity.isEmpty)
            const Text(
              'Nothing yet. Your activity will be recorded here as you work.',
              style: TextStyle(color: AppColors.muted, fontSize: 14, height: 1.5),
            )
          else
            for (int i = 0; i < activity.length; i++) ...<Widget>[
              _ActivityRow(entry: activity[i]),
              if (i != activity.length - 1) const Divider(height: 22),
            ],
        ],
      ),
    );
  }

  Widget _buildSettingsCard() {
    return AppCard(
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(Icons.settings_outlined, color: AppColors.accentText, size: 20),
              const SizedBox(width: 10),
              Text('Settings', style: Theme.of(context).textTheme.titleMedium),
            ],
          ),
          const SizedBox(height: 8),
          const Text(
            'Keys are stored on the server and never shown back. The status line only says whether a key is saved.',
            style: TextStyle(color: AppColors.muted, fontSize: 13, height: 1.5),
          ),
          const SizedBox(height: 20),
          Text(
            'MiMo panel key',
            style: Theme.of(context).textTheme.labelLarge,
          ),
          const SizedBox(height: 6),
          Text(
            _mimoSet == null
                ? 'Status: could not be checked'
                : (_mimoSet! ? 'Status: Key set' : 'Status: No key set'),
            style: const TextStyle(color: AppColors.muted, fontSize: 13),
          ),
          const SizedBox(height: 10),
          Align(
            alignment: Alignment.centerLeft,
            child: OutlinedButton(
              onPressed: _savingMimo ? null : _openMimoPopup,
              child: const Text('Set key'),
            ),
          ),
          if (_mimoMessage != null) ...<Widget>[
            const SizedBox(height: 10),
            Text(
              _mimoMessage!,
              style: const TextStyle(
                color: AppColors.muted,
                fontSize: 13,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
          const SizedBox(height: 26),
          const Divider(height: 1),
          const SizedBox(height: 20),
          Text(
            'Sign-in email',
            style: Theme.of(context).textTheme.labelLarge,
          ),
          const SizedBox(height: 6),
          const Text(
            'Sign-in codes are emailed from the system sender. This is the live state of that path, checked by the server itself, plus a one-tap delivery test to your own inbox.',
            style: TextStyle(color: AppColors.muted, fontSize: 13, height: 1.5),
          ),
          const SizedBox(height: 6),
          Text(
            _mailStatusText,
            style: const TextStyle(color: AppColors.muted, fontSize: 13),
          ),
          const SizedBox(height: 10),
          Align(
            alignment: Alignment.centerLeft,
            child: OutlinedButton(
              onPressed: _sendingMailTest ? null : _sendMailTest,
              child: _sendingMailTest
                  ? const SizedBox(
                      width: 18,
                      height: 18,
                      child: CircularProgressIndicator(strokeWidth: 2.2),
                    )
                  : const Text('Send test email'),
            ),
          ),
          if (_mailMessage != null) ...<Widget>[
            const SizedBox(height: 10),
            Text(
              _mailMessage!,
              style: TextStyle(
                color: AppColors.success,
                fontSize: 13,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
          const SizedBox(height: 26),
          const Divider(height: 1),
          const SizedBox(height: 20),
          Text(
            'GitHub token',
            style: Theme.of(context).textTheme.labelLarge,
          ),
          const SizedBox(height: 6),
          const Text(
            'For private repo access: saved per user, used only when your runs read private repositories.',
            style: TextStyle(color: AppColors.muted, fontSize: 13, height: 1.5),
          ),
          const SizedBox(height: 6),
          Text(
            _githubSet == null
                ? 'Status: could not be checked'
                : (_githubSet! ? 'Status: Key set' : 'Status: No key set'),
            style: const TextStyle(color: AppColors.muted, fontSize: 13),
          ),
          const SizedBox(height: 10),
          Align(
            alignment: Alignment.centerLeft,
            child: OutlinedButton(
              onPressed: _savingGithub ? null : _openGithubPopup,
              child: const Text('Save token'),
            ),
          ),
          if (_githubMessage != null) ...<Widget>[
            const SizedBox(height: 10),
            Text(
              _githubMessage!,
              style: const TextStyle(
                color: AppColors.muted,
                fontSize: 13,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
          const SizedBox(height: 26),
          const Divider(height: 1),
          const SizedBox(height: 20),
          _buildProviderRow(),
          if (_providerMessage != null) ...<Widget>[
            const SizedBox(height: 10),
            Text(
              _providerMessage!,
              style: TextStyle(
                color: AppColors.success,
                fontSize: 13,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
          if (_privileged) ...<Widget>[
            const SizedBox(height: 26),
            const Divider(height: 1),
            const SizedBox(height: 20),
            _buildJudgeRouteBlock(),
            if (_judgeRouteMessage != null) ...<Widget>[
              const SizedBox(height: 10),
              Text(
                _judgeRouteMessage!,
                style: TextStyle(
                  color: AppColors.success,
                  fontSize: 13,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ],
            const SizedBox(height: 26),
            const Divider(height: 1),
            const SizedBox(height: 20),
            _buildResultRecipientsBlock(),
            if (_resultRecipientsMessage != null) ...<Widget>[
              const SizedBox(height: 10),
              Text(
                _resultRecipientsMessage!,
                style: TextStyle(
                  color: AppColors.success,
                  fontSize: 13,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ],
            const SizedBox(height: 26),
            const Divider(height: 1),
            const SizedBox(height: 20),
            _buildEngineRulesBlock(),
            if (_engineRulesMessage != null) ...<Widget>[
              const SizedBox(height: 10),
              Text(
                _engineRulesMessage!,
                style: TextStyle(
                  color: AppColors.success,
                  fontSize: 13,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ],
            const SizedBox(height: 26),
            const Divider(height: 1),
            const SizedBox(height: 20),
            _buildEngineROIBlock(),
          ],
        ],
      ),
    );
  }
}




