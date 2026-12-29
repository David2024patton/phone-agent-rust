// Dashboard provider settings: part of the dashboard library
// (modularity lane, Lane 8, Critic 8, record 65). The
// State class stays whole in dashboard_screen.dart; its
// feature method groups live here as extensions in the
// same library.
part of '../dashboard_screen.dart';

mixin _DashboardProvider on State<DashboardScreen> {
  final TextEditingController _providerBaseUrlController =
      TextEditingController();

  final TextEditingController _providerModelController =
      TextEditingController();

  final TextEditingController _providerKeyController = TextEditingController();

  final TextEditingController _providerSearchController =
      TextEditingController();

  ProviderSettings? _providerSettings;

  bool _providerLoadFailed = false;

  String _providerChoice = 'server';

  String _providerSearch = '';

  bool _providerSequential = false;

  bool _providerClearKey = false;

  bool _providerSaving = false;

  // Success note only; a failed save pops up in an error box.
  String? _providerMessage;

  void _refreshDialogForm();
  Future<void> _openFormPopup(Widget Function(BuildContext) content);

  // Reads the account's model provider settings so the settings
  // row can summarize them. A failed read keeps the last known
  // state and only flags the row when nothing was ever loaded.
  Future<void> _refreshProviderSettings() async {
    try {
      final ProviderSettings settings =
          await widget.dashboardApi.fetchProviderSettings();
      if (mounted) {
        setState(() {
          _providerSettings = settings;
          _providerLoadFailed = false;
        });
      }
    } catch (_) {
      if (mounted) {
        setState(() => _providerLoadFailed = _providerSettings == null);
      }
    }
  }

  // Saves the popup's working copy. A typed key wins over a
  // pending removal: the update never carries both an api_key and
  // clear_key. On success the returned server state replaces the
  // local copy, which is what refreshes the settings row subtitle.
  Future<bool> _saveProvider() async {
    if (_providerSaving) {
      return false;
    }
    final String key = _providerKeyController.text.trim();
    final ProviderSettingsUpdate update = ProviderSettingsUpdate(
      provider: _providerChoice,
      baseUrl: _providerBaseUrlController.text.trim(),
      model: _providerModelController.text.trim(),
      sequential: _providerSequential,
      apiKey: key.isEmpty ? null : key,
      clearKey: key.isEmpty && _providerClearKey,
    );
    setState(() {
      _providerSaving = true;
      _providerMessage = null;
    });
    _refreshDialogForm();
    bool saved = false;
    try {
      final ProviderSettings settings =
          await widget.dashboardApi.saveProviderSettings(update);
      if (mounted) {
        saved = true;
        _providerKeyController.clear();
        setState(() {
          _providerSettings = settings;
          _providerLoadFailed = false;
          _providerClearKey = false;
          _providerChoice = settings.provider;
          _providerSequential = settings.sequential;
          _providerMessage = 'Model provider saved.';
        });
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } finally {
      if (mounted) {
        setState(() => _providerSaving = false);
      }
      _refreshDialogForm();
    }
    return saved;
  }

  // The Base URL hint for the provider currently picked. A
  // provider with a fixed catalog address names it; the
  // providers whose address belongs to the user (Azure, the
  // Cloudflare entries, Bedrock, a local model) say
  // what goes there instead.
  String _providerBaseUrlHint() {
    switch (_providerChoice) {
      case 'local':
        return 'Required. Example: http://100.69.46.95:8092/v1';
      case 'azure':
        return 'Your resource address, like https://your-resource.openai.azure.com';
      case 'cloudflare-workers-ai':
      case 'cloudflare-ai-gateway':
        return 'Paste your full Cloudflare gateway address';
      case 'amazon-bedrock':
        return 'Optional. Blank uses the AWS endpoint for your region.';
    }
    final String catalogDefault = providerDefaultBaseUrl(_providerChoice);
    if (catalogDefault.isNotEmpty) {
      return 'Optional. Blank uses $catalogDefault';
    }
    return 'Optional. Blank uses the provider default.';
  }

  // The Model hint. For Azure the field carries the deployment
  // name, and for Bedrock it carries the model or inference
  // profile ID; everywhere else it is the model name.
  String _providerModelHint() {
    switch (_providerChoice) {
      case 'azure':
        return 'Your deployment name on your Azure resource';
      case 'amazon-bedrock':
        return 'The Bedrock model or inference profile ID';
    }
    return 'The model name your provider expects';
  }

  // The API key label. Bedrock packs three values into the one
  // key field, so its label names them.
  String _providerKeyLabel() {
    if (_providerChoice == 'amazon-bedrock') {
      return 'Access key | secret | region';
    }
    return 'API key';
  }

  // Opens the provider popup with the form seeded from a fresh
  // read, so the values on screen are the server's current truth,
  // not whatever an earlier cancelled visit left behind.
  Future<void> _openProviderPopup() async {
    await _refreshProviderSettings();
    if (!mounted) {
      return;
    }
    final ProviderSettings? settings = _providerSettings;
    final String storedChoice = settings?.provider ?? 'server';
    final bool knownChoice = kProviderChoices.any(
      (({String value, String label, String note}) choice) =>
          choice.value == storedChoice,
    );
    setState(() {
      _providerChoice = knownChoice ? storedChoice : 'server';
      _providerBaseUrlController.text = settings?.baseUrl ?? '';
      _providerModelController.text = settings?.model ?? '';
      _providerKeyController.clear();
      _providerSearchController.clear();
      _providerSearch = '';
      _providerSequential = settings?.sequential ?? false;
      _providerClearKey = false;
      _providerMessage = null;
    });
    await _openFormPopup((BuildContext dialogContext) {
      final bool ownProvider = _providerChoice != 'server';
      final bool keySet = _providerSettings?.keySet ?? false;
      final String providerQuery = _providerSearch.trim().toLowerCase();
      final List<({String value, String label, String note})> providerMatches =
          kProviderChoices
              .where(
                (({String value, String label, String note}) choice) =>
                    providerQuery.isEmpty ||
                    choice.label.toLowerCase().contains(providerQuery) ||
                    choice.value.toLowerCase().contains(providerQuery),
              )
              .toList();
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.smart_toy_outlined,
                color: AppColors.accent,
                size: 22,
              ),
              const SizedBox(width: 10),
              Text(
                'Model provider',
                style: Theme.of(dialogContext).textTheme.titleLarge,
              ),
            ],
          ),
          const SizedBox(height: 8),
          const Text(
            'Pick the brain that fits the job. You can change it any time.',
            style: TextStyle(color: AppColors.muted, fontSize: 13, height: 1.5),
          ),
          const SizedBox(height: 18),
          Text('Provider', style: Theme.of(dialogContext).textTheme.labelLarge),
          const SizedBox(height: 10),
          TextField(
            controller: _providerSearchController,
            autocorrect: false,
            enableSuggestions: false,
            style: const TextStyle(color: AppColors.text, fontSize: 16),
            decoration: AppInput.decoration(
              label: 'Search providers',
              hint: 'Type a provider name',
              icon: Icons.search_outlined,
            ),
            onChanged: _providerSaving
                ? null
                : (String value) {
                    setState(() => _providerSearch = value);
                    _refreshDialogForm();
                  },
          ),
          const SizedBox(height: 10),
          if (providerMatches.isEmpty)
            const Text(
              'No provider matches that search.',
              style: TextStyle(color: AppColors.muted, fontSize: 13),
            )
          else
            SizedBox(
              height: 216,
              child: Material(
                type: MaterialType.transparency,
                child: ListView.builder(
                  itemCount: providerMatches.length,
                  itemBuilder: (BuildContext context, int index) {
                    final ({String value, String label, String note}) choice =
                        providerMatches[index];
                    final bool picked = _providerChoice == choice.value;
                    return ListTile(
                      dense: true,
                      selected: picked,
                      leading: Icon(
                        picked
                            ? Icons.check_circle_outline
                            : Icons.circle_outlined,
                        color: picked ? AppColors.accent : AppColors.muted,
                        size: 20,
                      ),
                      title: Text(
                        choice.label,
                        style: TextStyle(
                          color: AppColors.text,
                          fontSize: 14,
                          fontWeight:
                              picked ? FontWeight.w700 : FontWeight.w400,
                        ),
                      ),
                      subtitle: Text(
                        choice.value,
                        style: const TextStyle(
                          color: AppColors.muted,
                          fontSize: 12,
                        ),
                      ),
                      onTap: _providerSaving
                          ? null
                          : () {
                              setState(() => _providerChoice = choice.value);
                              _refreshDialogForm();
                            },
                    );
                  },
                ),
              ),
            ),
          const SizedBox(height: 10),
          Text(
            providerChoiceNote(_providerChoice),
            style: const TextStyle(
              color: AppColors.muted,
              fontSize: 13,
              height: 1.5,
            ),
          ),
          if (ownProvider) ...<Widget>[
            const SizedBox(height: 16),
            TextField(
              controller: _providerBaseUrlController,
              keyboardType: TextInputType.url,
              autocorrect: false,
              enableSuggestions: false,
              style: const TextStyle(color: AppColors.text, fontSize: 16),
              decoration: AppInput.decoration(
                label: 'Base URL',
                hint: _providerBaseUrlHint(),
                icon: Icons.link_outlined,
              ),
            ),
            const SizedBox(height: 14),
            TextField(
              controller: _providerModelController,
              autocorrect: false,
              enableSuggestions: false,
              style: const TextStyle(color: AppColors.text, fontSize: 16),
              decoration: AppInput.decoration(
                label: 'Model',
                hint: _providerModelHint(),
                icon: Icons.memory_outlined,
              ),
            ),
            const SizedBox(height: 14),
            TextField(
              controller: _providerKeyController,
              obscureText: true,
              enableSuggestions: false,
              autocorrect: false,
              style: const TextStyle(color: AppColors.text, fontSize: 16),
              decoration: AppInput.decoration(
                label: _providerKeyLabel(),
                hint: keySet
                    ? 'Leave blank to keep the saved key'
                    : (_providerChoice == 'amazon-bedrock'
                        ? 'Access key, secret, and region joined with | characters'
                        : 'Paste your API key'),
                icon: Icons.key_outlined,
              ),
            ),
            if (keySet && !_providerClearKey) ...<Widget>[
              const SizedBox(height: 10),
              Row(
                children: <Widget>[
                  const Icon(
                    Icons.check_circle_outline,
                    color: AppColors.success,
                    size: 16,
                  ),
                  const SizedBox(width: 6),
                  const Expanded(
                    child: Text(
                      'A key is saved for this account.',
                      style: TextStyle(color: AppColors.muted, fontSize: 13),
                    ),
                  ),
                  TextButton(
                    onPressed: _providerSaving
                        ? null
                        : () {
                            setState(() => _providerClearKey = true);
                            _refreshDialogForm();
                          },
                    child: const Text('Remove key'),
                  ),
                ],
              ),
            ],
            if (_providerClearKey) ...<Widget>[
              const SizedBox(height: 10),
              const Text(
                'The saved key will be removed when you save.',
                style: TextStyle(
                  color: AppColors.warn,
                  fontSize: 13,
                  fontWeight: FontWeight.w600,
                ),
              ),
            ],
          ],
          const SizedBox(height: 18),
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Switch(
                value: _providerSequential,
                onChanged: _providerSaving
                    ? null
                    : (bool value) {
                        setState(() => _providerSequential = value);
                        _refreshDialogForm();
                      },
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    const Text(
                      'Run critics one at a time',
                      style: TextStyle(
                        color: AppColors.text,
                        fontSize: 14,
                        fontWeight: FontWeight.w700,
                      ),
                    ),
                    const SizedBox(height: 3),
                    const Text(
                      'Slower, but a single local model is not swamped and calls do not stack up.',
                      style: TextStyle(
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
          if (_providerMessage != null) ...<Widget>[
            const SizedBox(height: 14),
            Text(
              _providerMessage!,
              style: const TextStyle(
                color: AppColors.success,
                fontSize: 13,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
          const SizedBox(height: 20),
          Row(
            mainAxisAlignment: MainAxisAlignment.end,
            children: <Widget>[
              OutlinedButton(
                onPressed: _providerSaving
                    ? null
                    : () => Navigator.of(dialogContext).pop(),
                child: const Text('Cancel'),
              ),
              const SizedBox(width: 12),
              ElevatedButton(
                onPressed: _providerSaving
                    ? null
                    : () async {
                        if (await _saveProvider() && dialogContext.mounted) {
                          Navigator.of(dialogContext).pop();
                        }
                      },
                child: _providerSaving
                    ? const SizedBox(
                        width: 18,
                        height: 18,
                        child: CircularProgressIndicator(strokeWidth: 2.2),
                      )
                    : const Text('Save'),
              ),
            ],
          ),
        ],
      );
    });
  }

  // The model provider entry is a row like the rest of the app:
  // a title, a plain subtitle that summarizes the current state,
  // and a tap that opens the settings popup.
  Widget _buildProviderRow() {
    final String subtitle = _providerLoadFailed && _providerSettings == null
        ? 'Status: could not be checked'
        : providerRowSubtitle(_providerSettings);
    return Material(
      color: Colors.transparent,
      child: InkWell(
        onTap: _providerSaving ? null : _openProviderPopup,
        borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.center,
          children: <Widget>[
            Container(
              width: 40,
              height: 40,
              alignment: Alignment.center,
              decoration: BoxDecoration(
                color: AppColors.accentSoft,
                borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
                border: Border.all(color: AppColors.accent, width: 2),
              ),
              child: const Icon(
                Icons.smart_toy_outlined,
                color: AppColors.accentText,
                size: 20,
              ),
            ),
            const SizedBox(width: 13),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  const Text(
                    'Model provider',
                    style: TextStyle(
                      color: AppColors.text,
                      fontSize: 14,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  const SizedBox(height: 4),
                  Text(
                    subtitle,
                    style: const TextStyle(
                      color: AppColors.muted,
                      fontSize: 12.5,
                      height: 1.4,
                    ),
                  ),
                ],
              ),
            ),
            const SizedBox(width: 10),
            const Icon(Icons.chevron_right, color: AppColors.muted, size: 22),
          ],
        ),
      ),
    );
  }
}
