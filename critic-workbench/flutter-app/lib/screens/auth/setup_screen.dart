import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../api/auth_gateway.dart';
import '../../theme/app_theme.dart';
import '../../widgets/app_card.dart';
import '../../widgets/app_input.dart';
import '../../widgets/app_popup.dart';
import '../../widgets/auth_frame.dart';

// Field labels take the theme label style, the same as the login
// screen, so a field never relies on its in-field placeholder text
// as the only label.

// First-run setup is two steps on one screen, the same shape as
// sign-in: an email, then the 6-digit code the server emails to
// it, and entering the code creates the first admin account.
// There is no password anywhere in this flow. The screen checks
// up front whether setup is still open, and a step answered with
// the closed refusal lands on the same closed state: the moment
// one account exists, setup is over for good.
class SetupScreen extends StatefulWidget {
  const SetupScreen({
    super.key,
    required this.setupGateway,
    required this.onBack,
    required this.onContinueToLogin,
  });

  final SetupGateway setupGateway;
  final VoidCallback onBack;
  final ValueChanged<String> onContinueToLogin;

  @override
  State<SetupScreen> createState() => _SetupScreenState();
}

class _SetupScreenState extends State<SetupScreen> {
  final GlobalKey<FormState> _formKey = GlobalKey<FormState>();
  final TextEditingController _emailController = TextEditingController();
  final TextEditingController _codeController = TextEditingController();
  bool _checking = true;
  bool _closed = false;
  bool _created = false;
  bool _submitting = false;
  bool _codeStep = false;
  bool _codeResent = false;

  @override
  void initState() {
    super.initState();
    _emailController.addListener(_onFieldsChanged);
    _codeController.addListener(_onFieldsChanged);
    _checkStatus();
  }

  @override
  void dispose() {
    _emailController.removeListener(_onFieldsChanged);
    _codeController.removeListener(_onFieldsChanged);
    _emailController.dispose();
    _codeController.dispose();
    super.dispose();
  }

  void _onFieldsChanged() {
    if (mounted) {
      setState(() {});
    }
  }

  String get _email => _emailController.text.trim();

  bool get _canRequestCode => _email.isNotEmpty;

  bool get _canCreate => _codeController.text.trim().length == 6;

  Future<void> _checkStatus() async {
    try {
      final bool open = await widget.setupGateway.setupStatus();
      if (mounted) {
        setState(() {
          _checking = false;
          _closed = !open;
        });
      }
    } catch (_) {
      if (mounted) {
        setState(() => _checking = false);
        showErrorPopup(
          context,
          'Setup status could not be confirmed. Reload and try again.',
        );
      }
    }
  }

  Future<void> _requestCode({required bool resend}) async {
    if (_submitting) {
      return;
    }
    if (!resend && !(_formKey.currentState?.validate() ?? false)) {
      return;
    }
    setState(() {
      _submitting = true;
    });
    try {
      await widget.setupGateway.requestSetupCode(email: _email);
      if (mounted) {
        setState(() {
          _codeStep = true;
          _codeResent = resend;
          _codeController.clear();
        });
      }
    } on SetupClosedException {
      if (mounted) {
        setState(() => _closed = true);
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        showErrorPopup(context, 'The code could not be sent. Try again.');
      }
    } finally {
      if (mounted) {
        setState(() => _submitting = false);
      }
    }
  }

  Future<void> _createAdmin() async {
    if (_submitting) {
      return;
    }
    if (!(_formKey.currentState?.validate() ?? false)) {
      return;
    }
    setState(() {
      _submitting = true;
    });
    try {
      await widget.setupGateway.createAdmin(
        email: _email,
        code: _codeController.text,
      );
      if (mounted) {
        setState(() => _created = true);
      }
    } on SetupClosedException {
      if (mounted) {
        setState(() => _closed = true);
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        showErrorPopup(context, 'The account was not created. Try again.');
      }
    } finally {
      if (mounted) {
        setState(() => _submitting = false);
      }
    }
  }

  void _useDifferentEmail() {
    setState(() {
      _codeStep = false;
      _codeResent = false;
      _codeController.clear();
    });
  }

  @override
  Widget build(BuildContext context) {
    return AuthFrame(
      title: _created ? 'Admin account created' : 'Create the admin account',
      body: _created
          ? 'Setup has closed. Log in with the account you just created.'
          : 'This first account becomes the workbench admin. Setup closes as soon as the account exists.',
      icon: Icons.admin_panel_settings_outlined,
      onBack: widget.onBack,
      child: _buildState(),
    );
  }

  Widget _buildState() {
    if (_checking) {
      return const Padding(
        padding: EdgeInsets.symmetric(vertical: 18),
        child: Row(
          children: <Widget>[
            SizedBox(
              width: 21,
              height: 21,
              child: CircularProgressIndicator(strokeWidth: 2.4),
            ),
            SizedBox(width: 14),
            Expanded(
              child: Text(
                'Checking whether first run setup is open...',
                style: TextStyle(color: AppColors.muted, fontSize: 14),
              ),
            ),
          ],
        ),
      );
    }
    if (_closed) {
      return _SetupMessage(
        icon: Icons.lock_outline,
        title: 'Setup is closed',
        body:
            'An account already exists, so the first run endpoint no longer accepts a new admin. Log in with the existing account.',
        actionLabel: 'Go to log in',
        onAction: () => widget.onContinueToLogin(''),
      );
    }
    if (_created) {
      return _SetupMessage(
        icon: Icons.check_circle_outline,
        title: 'The admin account is ready',
        body:
            'The setup endpoint is closed now. Log in with the same email: we email you a sign-in code.',
        actionLabel: 'Continue to log in',
        onAction: () => widget.onContinueToLogin(_email),
      );
    }
    return Form(
      key: _formKey,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          const AppCard(
            color: AppColors.surface,
            padding: EdgeInsets.all(14),
            child: Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Icon(Icons.info_outline, color: AppColors.warn, size: 20),
                SizedBox(width: 10),
                Expanded(
                  child: Text(
                    'This first account becomes the admin. We email the address a 6 digit code, and entering the code on the next step creates the account.',
                    style: TextStyle(
                      color: AppColors.muted,
                      fontSize: 13,
                      height: 1.5,
                    ),
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(height: 20),
          if (!_codeStep) ...<Widget>[
            Text('Admin email', style: Theme.of(context).textTheme.labelMedium),
            const SizedBox(height: 8),
            TextFormField(
              controller: _emailController,
              keyboardType: TextInputType.emailAddress,
              textInputAction: TextInputAction.done,
              autofillHints: const <String>[AutofillHints.username],
              style: const TextStyle(color: AppColors.text, fontSize: 16),
              decoration: AppInput.decoration(
                label: 'Admin email',
                hint: 'you@example.com',
                icon: Icons.mail_outline,
              ),
              onFieldSubmitted: (_) => _requestCode(resend: false),
              validator: (String? value) {
                final String email = value?.trim() ?? '';
                if (email.isEmpty || !email.contains('@') || !email.contains('.')) {
                  return 'Enter a valid email address.';
                }
                return null;
              },
            ),
            const SizedBox(height: 24),
            ElevatedButton(
              onPressed: (_submitting || !_canRequestCode)
                  ? null
                  : () => _requestCode(resend: false),
              child: _submitting
                  ? const SizedBox(
                      width: 21,
                      height: 21,
                      child: CircularProgressIndicator(strokeWidth: 2.4),
                    )
                  : const Text('Email me a code'),
            ),
            const SizedBox(height: 8),
            TextButton(
              onPressed: () => widget.onContinueToLogin(_email),
              child: const Text('Log in'),
            ),
          ] else ...<Widget>[
            Text(
              _codeResent
                  ? 'A new code was sent to $_email.'
                  : 'Code sent to $_email.',
              style: const TextStyle(
                color: AppColors.text,
                fontSize: 15,
                fontWeight: FontWeight.w600,
              ),
            ),
            const SizedBox(height: 18),
            Text('Code', style: Theme.of(context).textTheme.labelMedium),
            const SizedBox(height: 8),
            TextFormField(
              controller: _codeController,
              keyboardType: TextInputType.number,
              textInputAction: TextInputAction.done,
              autofillHints: const <String>[AutofillHints.oneTimeCode],
              inputFormatters: <TextInputFormatter>[
                FilteringTextInputFormatter.digitsOnly,
                LengthLimitingTextInputFormatter(6),
              ],
              style: const TextStyle(color: AppColors.text, fontSize: 16),
              decoration: AppInput.decoration(
                label: 'Code',
                hint: '6-digit code',
                icon: Icons.pin_outlined,
              ),
              onFieldSubmitted: (_) => _createAdmin(),
              validator: (String? value) {
                if ((value?.trim().length ?? 0) != 6) {
                  return 'Enter the 6-digit code from the email.';
                }
                return null;
              },
            ),
            const SizedBox(height: 10),
            const Text(
              'The code expires in 10 minutes.',
              style: TextStyle(color: AppColors.faint, fontSize: 12),
            ),
            const SizedBox(height: 24),
            ElevatedButton(
              onPressed: (_submitting || !_canCreate) ? null : _createAdmin,
              child: _submitting
                  ? const SizedBox(
                      width: 21,
                      height: 21,
                      child: CircularProgressIndicator(strokeWidth: 2.4),
                    )
                  : const Text('Create admin account'),
            ),
            const SizedBox(height: 10),
            // A Wrap, not a Row, for the same reason as the login
            // screen: the two actions share the width on wide
            // screens and stack on narrow ones.
            Wrap(
              alignment: WrapAlignment.spaceBetween,
              spacing: 8,
              runSpacing: 4,
              children: <Widget>[
                TextButton.icon(
                  onPressed: _submitting ? null : _useDifferentEmail,
                  icon: const Icon(Icons.arrow_back, size: 19),
                  label: const Text('Use a different email'),
                ),
                TextButton.icon(
                  onPressed: _submitting
                      ? null
                      : () => _requestCode(resend: true),
                  icon: const Icon(Icons.refresh, size: 19),
                  label: const Text('Send a new code'),
                ),
              ],
            ),
          ],
        ],
      ),
    );
  }
}

class _SetupMessage extends StatelessWidget {
  const _SetupMessage({
    required this.icon,
    required this.title,
    required this.body,
    required this.actionLabel,
    required this.onAction,
  });

  final IconData icon;
  final String title;
  final String body;
  final String actionLabel;
  final VoidCallback onAction;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Icon(icon, color: AppColors.success, size: 38),
        const SizedBox(height: 16),
        Text(
          title,
          textAlign: TextAlign.center,
          style: Theme.of(context).textTheme.titleLarge,
        ),
        const SizedBox(height: 9),
        Text(
          body,
          textAlign: TextAlign.center,
          style: Theme.of(context).textTheme.bodyMedium,
        ),
        const SizedBox(height: 22),
        ElevatedButton(onPressed: onAction, child: Text(actionLabel)),
      ],
    );
  }
}
