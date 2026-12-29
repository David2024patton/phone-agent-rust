import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../api/auth_gateway.dart';
import '../../api/models.dart';
import '../../theme/app_theme.dart';
import '../../widgets/app_input.dart';
import '../../widgets/app_popup.dart';
import '../../widgets/auth_frame.dart';
import 'signup_screen.dart';

// Each field carries a persistent label above it, in the theme's
// label style, so a field never relies on its in-field placeholder
// text as the only label.

// Sign-in is two steps on one screen: an email, then the 6-digit
// code the server emails to it. There is no password anywhere in
// this flow. The server checks membership openly (David's rule,
// 2026-10-31): an address with no account gets a plain "sign up
// first" answer here, never a code-sent claim with nothing sent,
// and only account addresses are emailed a code.
class LoginScreen extends StatefulWidget {
  const LoginScreen({
    super.key,
    required this.authGateway,
    required this.onBack,
    required this.onLogin,
    required this.onSetup,
    required this.setupOpen,
    this.initialEmail = '',
  });

  final AuthGateway authGateway;
  final VoidCallback onBack;
  final ValueChanged<AuthSession> onLogin;
  final VoidCallback onSetup;
  final bool setupOpen;
  final String initialEmail;

  @override
  State<LoginScreen> createState() => _LoginScreenState();
}

class _LoginScreenState extends State<LoginScreen> {
  final GlobalKey<FormState> _formKey = GlobalKey<FormState>();
  late final TextEditingController _emailController;
  final TextEditingController _codeController = TextEditingController();
  bool _submitting = false;
  bool _codeStep = false;
  bool _codeResent = false;
  bool _showSignup = false;
  bool _noAccount = false;

  @override
  void initState() {
    super.initState();
    _emailController = TextEditingController(text: widget.initialEmail);
    _emailController.addListener(_onFieldsChanged);
    _codeController.addListener(_onFieldsChanged);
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
      setState(() {
        // Editing the address retires the no-account guidance.
        _noAccount = false;
      });
    }
  }

  String get _email => _emailController.text.trim();

  bool get _canRequestCode => _email.isNotEmpty;

  bool get _canSignIn => _codeController.text.trim().length == 6;

  Future<void> _requestCode({required bool resend}) async {
    if (_submitting) {
      return;
    }
    if (!resend && !(_formKey.currentState?.validate() ?? false)) {
      return;
    }
    setState(() {
      _submitting = true;
      _noAccount = false;
    });
    try {
      await widget.authGateway.requestLoginCode(email: _email);
      if (mounted) {
        setState(() {
          _codeStep = true;
          _codeResent = resend;
          _codeController.clear();
        });
      }
    } on ApiException catch (error) {
      if (mounted) {
        if (error.statusCode == 404) {
          // No account for that address: guidance, not an error,
          // and the Create account route below is the way forward.
          setState(() => _noAccount = true);
        } else if (error.statusCode == 429) {
          showErrorPopup(
            context,
            'Too many code requests. Wait a few minutes and try again.',
          );
        } else {
          showErrorPopup(context, error.message);
        }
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

  Future<void> _signIn() async {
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
      final AuthSession session = await widget.authGateway.login(
        email: _email,
        code: _codeController.text,
      );
      if (mounted) {
        widget.onLogin(session);
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        showErrorPopup(context, 'Sign in failed. Try again.');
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
    if (_showSignup) {
      return SignupScreen(
        authGateway: widget.authGateway,
        onBack: widget.onBack,
        onSignup: widget.onLogin,
        onBackToLogin: () => setState(() => _showSignup = false),
      );
    }
    return AuthFrame(
      title: 'Log in',
      body: 'Use the email for your workbench account. We email you a 6-digit code to sign in.',
      onBack: widget.onBack,
      child: Form(
        key: _formKey,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            if (!_codeStep) ...<Widget>[
              Text(
                'Email',
                style: Theme.of(context).textTheme.labelMedium,
              ),
              const SizedBox(height: 8),
              TextFormField(
                controller: _emailController,
                keyboardType: TextInputType.emailAddress,
                textInputAction: TextInputAction.done,
                autofillHints: const <String>[AutofillHints.username],
                style: const TextStyle(color: AppColors.text, fontSize: 16),
                decoration: AppInput.decoration(
                  label: 'Email',
                  hint: 'you@example.com',
                  icon: Icons.mail_outline,
                ),
                onFieldSubmitted: (_) => _requestCode(resend: false),
                validator: (String? value) {
                  final String email = value?.trim() ?? '';
                  if (email.isEmpty || !email.contains('@')) {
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
              if (_noAccount) ...<Widget>[
                const SizedBox(height: 14),
                const Text(
                  'No account with that email yet. Create an account first: tap Create account below and you are signed in right away.',
                  textAlign: TextAlign.center,
                  style: TextStyle(color: AppColors.warn, fontSize: 13, height: 1.5),
                ),
              ],
              const SizedBox(height: 18),
              const Divider(height: 1),
              const SizedBox(height: 8),
              TextButton.icon(
                onPressed: () => setState(() => _showSignup = true),
                icon: const Icon(Icons.person_add_outlined, size: 19),
                label: const Text('Create account'),
              ),
              const Text(
                'New here? Create an account and you are signed in right away.',
                textAlign: TextAlign.center,
                style: TextStyle(color: AppColors.faint, fontSize: 12),
              ),
              if (widget.setupOpen) ...<Widget>[
                const SizedBox(height: 18),
                const Divider(height: 1),
                const SizedBox(height: 8),
                TextButton.icon(
                  onPressed: widget.onSetup,
                  icon: const Icon(Icons.admin_panel_settings_outlined, size: 19),
                  label: const Text('Create the admin account'),
                ),
                const Text(
                  'First run setup is still open because no account exists.',
                  textAlign: TextAlign.center,
                  style: TextStyle(color: AppColors.faint, fontSize: 12),
                ),
              ],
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
              Text(
                'Code',
                style: Theme.of(context).textTheme.labelMedium,
              ),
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
                onFieldSubmitted: (_) => _signIn(),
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
                onPressed: (_submitting || !_canSignIn) ? null : _signIn,
                child: _submitting
                    ? const SizedBox(
                        width: 21,
                        height: 21,
                        child: CircularProgressIndicator(strokeWidth: 2.4),
                      )
                    : const Text('Sign in'),
              ),
              const SizedBox(height: 10),
              // A Wrap, not a Row: the two actions share the width
              // on wide screens and stack on narrow ones instead of
              // overflowing the card.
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
      ),
    );
  }
}
