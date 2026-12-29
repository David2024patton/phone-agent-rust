// Dashboard mail, MiMo, and GitHub keys: part of the dashboard library
// (modularity lane, Lane 8, Critic 8, record 65). The
// State class stays whole in dashboard_screen.dart; its
// feature method groups live here as extensions in the
// same library.
part of '../dashboard_screen.dart';

mixin _DashboardKeys on State<DashboardScreen> {
  final TextEditingController _mimoController = TextEditingController();

  final TextEditingController _githubController = TextEditingController();

  bool? _mimoSet;

  bool _savingMimo = false;

  String? _mimoMessage;

  Map<String, dynamic>? _mailStatus;

  bool _mailStatusFailed = false;

  bool _sendingMailTest = false;

  // Success note only; mail failures pop up in an error box.
  String? _mailMessage;

  bool? _githubSet;

  bool _savingGithub = false;

  // Model provider settings: the last state the server reported,
  // plus the popup's working copy. The form fields are seeded from
  // the server state each time the popup opens, so the popup never
  // shows stale values typed in an earlier, cancelled visit.
  String? _githubMessage;

  void _refreshDialogForm();
  Future<void> _openFormPopup(Widget Function(BuildContext) content);

  String get _mailStatusText {
    final Map<String, dynamic>? mail = _mailStatus;
    if (mail == null) {
      return _mailStatusFailed ? 'Status: could not be checked' : 'Status: checking';
    }
    if (mail['configured'] != true) {
      return 'Status: NOT CONFIGURED. Codes are written to the server log only; nobody gets an email.';
    }
    final String host = (mail['smtp_host'] as String?) ?? '';
    final String probe = (mail['probe'] as String?) ?? 'not_run';
    final String probeText = switch (probe) {
      'ok' => 'self-check passed',
      'not_run' => 'self-check not run yet',
      _ => 'self-check FAILED: $probe',
    };
    return 'Status: sending via $host. $probeText.';
  }

  Future<void> _sendMailTest() async {
    if (_sendingMailTest) {
      return;
    }
    setState(() {
      _sendingMailTest = true;
      _mailMessage = null;
    });
    try {
      final Map<String, dynamic> result = await widget.dashboardApi.sendMailTest();
      if (mounted) {
        if (result['sent'] == true) {
          setState(() {
            _mailMessage = 'Test code sent to ${result['to']}. Check that inbox.';
          });
        } else {
          showErrorPopup(
            context,
            (result['error'] as String?) ??
                'The test email could not be sent.',
          );
        }
      }
      // Refresh the status line: the test also re-runs the probe.
      try {
        final Map<String, dynamic> mail = await widget.dashboardApi.fetchMailStatus();
        if (mounted) {
          setState(() => _mailStatus = mail);
        }
      } catch (_) {
        // The test result above is the message that matters.
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } finally {
      if (mounted) {
        setState(() => _sendingMailTest = false);
      }
    }
  }

  Future<bool> _saveMimo() async {
    final String key = _mimoController.text.trim();
    if (_savingMimo) {
      return false;
    }
    if (key.isEmpty) {
      showErrorPopup(context, 'Paste the key first.');
      return false;
    }
    setState(() {
      _savingMimo = true;
      _mimoMessage = null;
    });
    _refreshDialogForm();
    bool saved = false;
    try {
      await widget.dashboardApi.setMimoKey(key);
      if (mounted) {
        saved = true;
        _mimoController.clear();
        setState(() {
          _mimoSet = true;
          _mimoMessage = 'Panel key saved.';
        });
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } finally {
      if (mounted) {
        setState(() => _savingMimo = false);
      }
      _refreshDialogForm();
    }
    return saved;
  }

  Future<bool> _saveGithub() async {
    final String token = _githubController.text.trim();
    if (_savingGithub) {
      return false;
    }
    if (token.isEmpty) {
      showErrorPopup(context, 'Paste the token first.');
      return false;
    }
    setState(() {
      _savingGithub = true;
      _githubMessage = null;
    });
    _refreshDialogForm();
    bool saved = false;
    try {
      await widget.dashboardApi.setGithubToken(token);
      if (mounted) {
        saved = true;
        _githubController.clear();
        setState(() {
          _githubSet = true;
          _githubMessage = 'GitHub token saved.';
        });
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } finally {
      if (mounted) {
        setState(() => _savingGithub = false);
      }
      _refreshDialogForm();
    }
    return saved;
  }

  Future<void> _openMimoPopup() {
    return _openFormPopup((BuildContext dialogContext) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(Icons.key_outlined, color: AppColors.accent, size: 22),
              const SizedBox(width: 10),
              Text(
                'MiMo panel key',
                style: Theme.of(dialogContext).textTheme.titleLarge,
              ),
            ],
          ),
          const SizedBox(height: 8),
          const Text(
            'The key is stored on the server and never shown back.',
            style: TextStyle(color: AppColors.muted, fontSize: 13, height: 1.5),
          ),
          const SizedBox(height: 16),
          TextField(
            controller: _mimoController,
            obscureText: true,
            enableSuggestions: false,
            autocorrect: false,
            style: const TextStyle(color: AppColors.text, fontSize: 16),
            decoration: AppInput.decoration(
              label: 'Panel key',
              hint: 'Paste the MiMo API key',
              icon: Icons.key_outlined,
            ),
          ),
          if (_mimoMessage != null) ...<Widget>[
            const SizedBox(height: 12),
            Text(
              _mimoMessage!,
              style: const TextStyle(
                color: AppColors.muted,
                fontSize: 13,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
          const SizedBox(height: 18),
          Align(
            alignment: Alignment.centerRight,
            child: ElevatedButton(
              onPressed: _savingMimo
                  ? null
                  : () async {
                      if (await _saveMimo() && dialogContext.mounted) {
                        Navigator.of(dialogContext).pop();
                      }
                    },
              child: _savingMimo
                  ? const SizedBox(
                      width: 18,
                      height: 18,
                      child: CircularProgressIndicator(strokeWidth: 2.2),
                    )
                  : const Text('Set key'),
            ),
          ),
        ],
      );
    });
  }

  Future<void> _openGithubPopup() {
    return _openFormPopup((BuildContext dialogContext) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(Icons.vpn_key_outlined, color: AppColors.accent, size: 22),
              const SizedBox(width: 10),
              Text(
                'GitHub token',
                style: Theme.of(dialogContext).textTheme.titleLarge,
              ),
            ],
          ),
          const SizedBox(height: 8),
          const Text(
            'For private repo access: saved per user, used only when your runs read private repositories.',
            style: TextStyle(color: AppColors.muted, fontSize: 13, height: 1.5),
          ),
          const SizedBox(height: 16),
          TextField(
            controller: _githubController,
            obscureText: true,
            enableSuggestions: false,
            autocorrect: false,
            style: const TextStyle(color: AppColors.text, fontSize: 16),
            decoration: AppInput.decoration(
              label: 'GitHub token',
              hint: 'Paste your GitHub token',
              icon: Icons.vpn_key_outlined,
            ),
          ),
          if (_githubMessage != null) ...<Widget>[
            const SizedBox(height: 12),
            Text(
              _githubMessage!,
              style: const TextStyle(
                color: AppColors.muted,
                fontSize: 13,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
          const SizedBox(height: 18),
          Align(
            alignment: Alignment.centerRight,
            child: ElevatedButton(
              onPressed: _savingGithub
                  ? null
                  : () async {
                      if (await _saveGithub() && dialogContext.mounted) {
                        Navigator.of(dialogContext).pop();
                      }
                    },
              child: _savingGithub
                  ? const SizedBox(
                      width: 18,
                      height: 18,
                      child: CircularProgressIndicator(strokeWidth: 2.2),
                    )
                  : const Text('Save token'),
            ),
          ),
        ],
      );
    });
  }
}
