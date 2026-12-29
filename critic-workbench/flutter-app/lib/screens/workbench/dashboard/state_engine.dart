// Dashboard engine rules and ROI: part of the dashboard library
// (modularity lane, Lane 8, Critic 8, record 65). The
// State class stays whole in dashboard_screen.dart; its
// feature method groups live here as extensions in the
// same library.
part of '../dashboard_screen.dart';

mixin _DashboardEngine on State<DashboardScreen> {
  List<EngineRuleEntry>? _engineRules;

  // Engine ROI (admin only): what the deterministic
  // engine earns, per run and in total (TODO T-I.16).
  bool _engineRulesLoadFailed = false;

  EngineROIReport? _engineROI;

  bool _engineROILoadFailed = false;

  bool _engineRulesBusy = false;

  // Success note only; failed rule changes pop up in an
  // error box.
  String? _engineRulesMessage;

  bool get _privileged;

  // Reads the engine rules for the owner controls block,
  // under the same privileged gate as the judge route read.
  // A failed read keeps the last known list and only flags
  // the block when nothing was ever loaded.
  Future<void> _refreshEngineRules() async {
    if (!_privileged && !isPrivilegedRole(widget.profile.role)) {
      return;
    }
    try {
      final List<EngineRuleEntry> rules =
          await widget.dashboardApi.fetchEngineRules();
      if (mounted) {
        setState(() {
          _engineRules = rules;
          _engineRulesLoadFailed = false;
        });
      }
    } catch (_) {
      if (mounted) {
        setState(() => _engineRulesLoadFailed = _engineRules == null);
      }
    }
  }

  // Reads the engine ROI report for the block under the
  // engine rules, under the same privileged gate. A failed
  // read keeps the last known report and only flags the
  // block when nothing was ever loaded.
  Future<void> _refreshEngineROI() async {
    if (!_privileged && !isPrivilegedRole(widget.profile.role)) {
      return;
    }
    try {
      final EngineROIReport report = await widget.dashboardApi.fetchEngineROI();
      if (mounted) {
        setState(() {
          _engineROI = report;
          _engineROILoadFailed = false;
        });
      }
    } catch (_) {
      if (mounted) {
        setState(() => _engineROILoadFailed = _engineROI == null);
      }
    }
  }

  // Enables or disables one engine rule through the PATCH
  // door: Enable lands on active, Disable on disabled. The
  // list reloads after the change so the row shows the
  // server's own record of it.
  Future<void> _setEngineRuleStatus(EngineRuleEntry rule, String status) async {
    if (_engineRulesBusy || rule.status == status) {
      return;
    }
    setState(() {
      _engineRulesBusy = true;
      _engineRulesMessage = null;
    });
    try {
      final EngineRuleEntry updated = await widget.dashboardApi
          .setEngineRuleStatus(rule.id, status);
      if (mounted) {
        setState(() {
          _engineRulesMessage =
              '${rule.id} is now ${engineRuleStatusLabel(updated.status).toLowerCase()}.';
        });
      }
      await _refreshEngineRules();
    } catch (e) {
      if (mounted) {
        showErrorPopup(context, 'Could not change ${rule.id}: $e');
      }
    } finally {
      if (mounted) {
        setState(() => _engineRulesBusy = false);
      }
    }
  }

  // Deletes one engine rule after a confirmation. The
  // server's answer names the real shape: a learned rule is
  // removed; a seed rule is tombstoned (disabled and marked
  // deleted) so a restart cannot bring it back.
  Future<void> _deleteEngineRule(EngineRuleEntry rule) async {
    if (_engineRulesBusy) {
      return;
    }
    final bool? confirmed = await showDialog<bool>(
      context: context,
      builder:
          (BuildContext dialogContext) => AlertDialog(
            title: const Text('Delete engine rule'),
            content: Text(
              rule.isLearned
                  ? 'Delete ${rule.id}? It is removed for good. If the panel finds the same defect again, the engine can learn it again.'
                  : 'Delete ${rule.id}? Seed rules cannot be removed outright, so it is disabled and marked deleted, and a restart cannot bring it back.',
            ),
            actions: <Widget>[
              TextButton(
                onPressed: () => Navigator.of(dialogContext).pop(false),
                child: const Text('Cancel'),
              ),
              TextButton(
                onPressed: () => Navigator.of(dialogContext).pop(true),
                child: const Text('Delete'),
              ),
            ],
          ),
    );
    if (confirmed != true || !mounted) {
      return;
    }
    setState(() {
      _engineRulesBusy = true;
      _engineRulesMessage = null;
    });
    try {
      final Map<String, dynamic> result = await widget.dashboardApi
          .deleteEngineRule(rule.id);
      if (mounted) {
        setState(() {
          _engineRulesMessage =
              result['tombstoned'] == true
                  ? '${rule.id} deleted: disabled and marked deleted, so a restart cannot bring it back.'
                  : '${rule.id} deleted.';
        });
      }
      await _refreshEngineRules();
    } catch (e) {
      if (mounted) {
        showErrorPopup(context, 'Could not delete ${rule.id}: $e');
      }
    } finally {
      if (mounted) {
        setState(() => _engineRulesBusy = false);
      }
    }
  }

  // The engine rules block: every seed and learned rule of
  // the deterministic rule engine, with its hit count,
  // dispute rate, verification proof, and Enable, Disable,
  // and Delete controls. It sits under the results email
  // copies block in the admin's settings card. The engine's
  // catches cost zero LLM tokens; this block is where the
  // owner sees what it caught and reins in a rule that
  // misbehaves.
  Widget _buildEngineRulesBlock() {
    final List<EngineRuleEntry>? rules = _engineRules;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Text(
          'Rule engine rules',
          style: Theme.of(context).textTheme.labelLarge,
        ),
        const SizedBox(height: 6),
        const Text(
          'The deterministic checks that run before the panel, at zero LLM tokens. Learned rules carry the proof they were verified with. Disabling a rule stops its catches on the next run.',
          style: TextStyle(color: AppColors.muted, fontSize: 13, height: 1.5),
        ),
        const SizedBox(height: 10),
        if (rules == null)
          Text(
            _engineRulesLoadFailed
                ? 'Status: could not be checked'
                : 'Status: checking',
            style: const TextStyle(color: AppColors.muted, fontSize: 13),
          )
        else if (rules.isEmpty)
          const Text(
            'No engine rules are stored yet.',
            style: TextStyle(color: AppColors.muted, fontSize: 13),
          )
        else
          for (final EngineRuleEntry rule in rules) _buildEngineRuleRow(rule),
      ],
    );
  }

  // The engine ROI block (admin only, TODO T-I.16): what
  // the deterministic engine earns. Totals first, then the
  // newest runs that had catches. The tokens-saved figure
  // is an estimate and the block says so in plain words;
  // the times are measured.
  Widget _buildEngineROIBlock() {
    final EngineROIReport? report = _engineROI;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Text(
          'Rule engine return',
          style: Theme.of(context).textTheme.labelLarge,
        ),
        const SizedBox(height: 6),
        const Text(
          'What the engine catches before the panel runs, at zero LLM tokens. Tokens saved is an estimate at the server\'s configured rate per catch; the times are measured.',
          style: TextStyle(color: AppColors.muted, fontSize: 13, height: 1.5),
        ),
        const SizedBox(height: 10),
        if (report == null)
          Text(
            _engineROILoadFailed
                ? 'Status: could not be checked'
                : 'Status: checking',
            style: const TextStyle(color: AppColors.muted, fontSize: 13),
          )
        else if (report.totals.runs == 0)
          const Text(
            'No runs yet, so the engine has had nothing to catch.',
            style: TextStyle(color: AppColors.muted, fontSize: 13),
          )
        else ...<Widget>[
          Text(
            engineROITotalsLine(report),
            style: const TextStyle(
              color: AppColors.text,
              fontSize: 13.5,
              height: 1.5,
              fontWeight: FontWeight.w600,
            ),
          ),
          for (final EngineROIRun run in report.runs
              .where((EngineROIRun r) => r.engineFindings > 0)
              .take(10))
            Padding(
              padding: const EdgeInsets.only(top: 8),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Text(
                    run.title.isNotEmpty ? run.title : run.runId,
                    style: const TextStyle(
                      color: AppColors.text,
                      fontSize: 13,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  const SizedBox(height: 2),
                  Text(
                    engineROIRunLine(run),
                    style: const TextStyle(
                      color: AppColors.muted,
                      fontSize: 12.5,
                      height: 1.4,
                    ),
                  ),
                ],
              ),
            ),
        ],
      ],
    );
  }

  Widget _buildEngineRuleRow(EngineRuleEntry rule) {
    final String title = rule.title.isNotEmpty ? rule.title : rule.id;
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 9),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      title,
                      style: const TextStyle(
                        color: AppColors.text,
                        fontSize: 14,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                    const SizedBox(height: 3),
                    Text(
                      '${rule.id} - ${rule.isLearned ? 'Learned' : 'Seed'} - ${engineRuleStatusLabel(rule.status)}${rule.deleted ? ' - Deleted' : ''}',
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 12.5,
                        height: 1.4,
                      ),
                    ),
                    const SizedBox(height: 3),
                    Text(
                      engineRuleCounterLine(rule),
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 12.5,
                        height: 1.4,
                      ),
                    ),
                    const SizedBox(height: 3),
                    Text(
                      engineRuleProofLine(rule),
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 12.5,
                        height: 1.4,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
          const SizedBox(height: 8),
          Wrap(
            spacing: 8,
            children: <Widget>[
              OutlinedButton(
                onPressed:
                    _engineRulesBusy || rule.isActive
                        ? null
                        : () => _setEngineRuleStatus(rule, 'active'),
                child: const Text('Enable'),
              ),
              OutlinedButton(
                onPressed:
                    _engineRulesBusy || rule.status == 'disabled'
                        ? null
                        : () => _setEngineRuleStatus(rule, 'disabled'),
                child: const Text('Disable'),
              ),
              OutlinedButton(
                onPressed:
                    _engineRulesBusy ? null : () => _deleteEngineRule(rule),
                child: const Text('Delete'),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
