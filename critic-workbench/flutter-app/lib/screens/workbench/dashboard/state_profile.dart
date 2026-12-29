// Dashboard profile: part of the dashboard library
// (modularity lane, Lane 8, Critic 8, record 65). The
// State class stays whole in dashboard_screen.dart; its
// feature method groups live here as extensions in the
// same library.
part of '../dashboard_screen.dart';

mixin _DashboardProfile on State<DashboardScreen> {
  Uint8List? _avatarBytes;

  final TextEditingController _nameController = TextEditingController();

  bool _savingProfile = false;

  // Success notes only ('Name saved.'); failures pop up in an
  // error box instead of landing in this channel.
  String? _profileMessage;

  String _selectedColorHex = '';

  bool get _privileged;
  String get _role;
  String get _displayName;
  String get _displayEmail;
  Color get _userColor;
  void _refreshDialogForm();
  Future<void> _openFormPopup(Widget Function(BuildContext) content);

  Future<bool> _saveName() async {
    final String name = _nameController.text.trim();
    if (_savingProfile) {
      return false;
    }
    if (name.isEmpty) {
      showErrorPopup(context, 'Enter a name first.');
      return false;
    }
    setState(() {
      _savingProfile = true;
      _profileMessage = null;
    });
    _refreshDialogForm();
    bool saved = false;
    try {
      await widget.dashboardApi.updateProfile(name: name);
      if (mounted) {
        saved = true;
        setState(() => _profileMessage = 'Name saved.');
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } finally {
      if (mounted) {
        setState(() => _savingProfile = false);
      }
      _refreshDialogForm();
    }
    return saved;
  }

  // Change photo goes through the shared upload picker seam, then
  // POST /api/me/avatar, then re-reads the avatar so the card shows
  // exactly what the server stored. No state changes before the
  // picker returns: a cancelled picker never completes its future
  // and the card is left untouched.
  Future<void> _changePhoto() async {
    if (_savingProfile) {
      return;
    }
    final List<PickedUploadFile> picked = await pickUploadFiles();
    if (picked.isEmpty || !mounted) {
      return;
    }
    final PickedUploadFile file = picked.first;
    setState(() {
      _savingProfile = true;
      _profileMessage = null;
    });
    try {
      await widget.dashboardApi.uploadAvatar(file.bytes, file.name);
      final Uint8List? avatar = await widget.dashboardApi.fetchAvatar();
      if (mounted) {
        setState(() {
          _avatarBytes = avatar ?? Uint8List.fromList(file.bytes);
          _profileMessage = 'Photo saved.';
        });
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } finally {
      if (mounted) {
        setState(() => _savingProfile = false);
      }
    }
  }

  Future<void> _pickColor(String hex) async {
    if (_savingProfile || hex == _selectedColorHex) {
      return;
    }
    setState(() {
      _selectedColorHex = hex;
      _savingProfile = true;
      _profileMessage = null;
    });
    _refreshDialogForm();
    try {
      await widget.dashboardApi.updateProfile(colorHex: hex);
      if (mounted) {
        setState(() => _profileMessage = 'Color saved.');
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } finally {
      if (mounted) {
        setState(() => _savingProfile = false);
      }
      _refreshDialogForm();
    }
  }

  Future<void> _openProfilePopup() {
    return _openFormPopup((BuildContext dialogContext) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(Icons.edit_outlined, color: AppColors.accent, size: 22),
              const SizedBox(width: 10),
              Text(
                'Edit name and color',
                style: Theme.of(dialogContext).textTheme.titleLarge,
              ),
            ],
          ),
          const SizedBox(height: 18),
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Expanded(
                child: TextField(
                  controller: _nameController,
                  textInputAction: TextInputAction.done,
                  style: const TextStyle(color: AppColors.text, fontSize: 16),
                  decoration: AppInput.decoration(
                    label: 'Name',
                    hint: 'Your name',
                    icon: Icons.person_outline,
                  ),
                  onSubmitted: (_) async {
                    if (await _saveName() && dialogContext.mounted) {
                      Navigator.of(dialogContext).pop();
                    }
                  },
                ),
              ),
              const SizedBox(width: 12),
              Padding(
                padding: const EdgeInsets.only(top: 4),
                child: OutlinedButton(
                  onPressed: _savingProfile
                      ? null
                      : () async {
                          if (await _saveName() && dialogContext.mounted) {
                            Navigator.of(dialogContext).pop();
                          }
                        },
                  child: _savingProfile
                      ? const SizedBox(
                          width: 18,
                          height: 18,
                          child: CircularProgressIndicator(strokeWidth: 2.2),
                        )
                      : const Text('Save name'),
                ),
              ),
            ],
          ),
          const SizedBox(height: 16),
          Wrap(
            spacing: 12,
            runSpacing: 12,
            children: <Widget>[
              for (final ({String hex, String label}) swatch in kCandyPalette)
                _ColorSwatch(
                  color: parseHexColor(swatch.hex) ?? AppColors.accent,
                  label: swatch.label,
                  selected: _selectedColorHex.toUpperCase() == swatch.hex,
                  onTap: () => _pickColor(swatch.hex),
                ),
            ],
          ),
          if (_profileMessage != null) ...<Widget>[
            const SizedBox(height: 14),
            Text(
              _profileMessage!,
              style: const TextStyle(
                color: AppColors.success,
                fontSize: 13,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
        ],
      );
    });
  }

  Widget _buildProfileCard() {
    final String name = _displayName;
    final String email = _displayEmail;
    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              _ProfileAvatar(
                bytes: _avatarBytes,
                initials: initialsFor(name, email),
                color: _userColor,
              ),
              const SizedBox(width: 16),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      name.isEmpty ? email : name,
                      style: Theme.of(context).textTheme.titleMedium,
                    ),
                    const SizedBox(height: 4),
                    Text(
                      email,
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 13,
                      ),
                    ),
                    const SizedBox(height: 10),
                    StatusChip(
                      label: roleWord(_role),
                      color: _privileged ? AppColors.accentText : AppColors.muted,
                      backgroundColor: AppColors.surface,
                      icon: Icons.person_pin_outlined,
                    ),
                    const SizedBox(height: 12),
                    Align(
                      alignment: Alignment.centerLeft,
                      child: OutlinedButton.icon(
                        onPressed: _savingProfile ? null : _changePhoto,
                        icon: const Icon(Icons.photo_camera_outlined, size: 18),
                        label: const Text('Change photo'),
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
          const SizedBox(height: 22),
          Align(
            alignment: Alignment.centerLeft,
            child: OutlinedButton.icon(
              onPressed: _savingProfile ? null : _openProfilePopup,
              icon: const Icon(Icons.edit_outlined, size: 18),
              label: const Text('Edit name and color'),
            ),
          ),
          if (_profileMessage != null) ...<Widget>[
            const SizedBox(height: 14),
            Text(
              _profileMessage!,
              style: const TextStyle(
                color: AppColors.success,
                fontSize: 13,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
        ],
      ),
    );
  }
}
