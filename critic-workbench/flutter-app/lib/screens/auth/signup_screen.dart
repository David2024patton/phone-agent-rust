import 'package:flutter/material.dart';
import 'package:flutter/services.dart';

import '../../api/auth_gateway.dart';
import '../../api/models.dart';
import '../../theme/app_theme.dart';
import '../../widgets/app_input.dart';
import '../../widgets/app_popup.dart';
import '../../widgets/auth_frame.dart';

// Field labels take the theme label style, the same as the login
// screen, so a field never relies on its in-field placeholder text
// as the only label.

// Public signup: anyone can create an account, in the same two-step
// code shape as sign-in. Step one collects name and email and asks
// the server to email a 6-digit code; step two trades the code for
// the account and a session, and the user is signed in straight
// away. The server decides the role and the website limit (the two
// owner emails get the owner role). Membership is checked openly
// (David's rule, 2026-10-31): an address that already has an
// account is told so here and routed to log in, and no code is
// sent for it from this door.
class SignupScreen extends StatefulWidget {
  const SignupScreen({
    super.key,
    required this.authGateway,
    required this.onBack,
    required this.onSignup,
    required this.onBackToLogin,
  });

  final AuthGateway authGateway;
  final VoidCallback onBack;
  final ValueChanged<AuthSession> onSignup;
  final VoidCallback onBackToLogin;

  @override
  State<SignupScreen> createState() => _SignupScreenState();
}

class _SignupScreenState extends State<SignupScreen> {
  final GlobalKey<FormState> _formKey = GlobalKey<FormState>();
  final TextEditingController _nameController = TextEditingController();
  final TextEditingController _emailController = TextEditingController();
  final TextEditingController _codeController = TextEditingController();
  bool _submitting = false;
  bool _codeStep = false;
  bool _codeResent = false;
  bool _alreadyRegistered = false;

  @override
  void initState() {
    super.initState();
    _nameController.addListener(_onFieldsChanged);
    _emailController.addListener(_onFieldsChanged);
    _codeController.addListener(_onFieldsChanged);
  }

  @override
  void dispose() {
    _nameController.removeListener(_onFieldsChanged);
    _emailController.removeListener(_onFieldsChanged);
    _codeController.removeListener(_onFieldsChanged);
    _nameController.dispose();
    _emailController.dispose();
    _codeController.dispose();
    super.dispose();
  }

  void _onFieldsChanged() {
    if (mounted) {
      setState(() {
        // Editing a field retires the already-registered guidance.
        _alreadyRegistered = false;
      });
    }
  }

  String get _email => _emailController.text.trim();

  bool get _canRequestCode =>
      _nameController.text.trim().isNotEmpty && _email.isNotEmpty;

  bool get _canCreateAccount => _codeController.text.trim().length == 6;

  Future<void> _requestCode({required bool resend}) async {
    if (_submitting) {
      return;
    }
    if (!resend && !(_formKey.currentState?.validate() ?? false)) {
      return;
    }
    setState(() {
      _submitting = true;
      _alreadyRegistered = false;
    });
    try {
      await widget.authGateway.requestSignupCode(email: _email);
      if (mounted) {
        setState(() {
          _codeStep = true;
          _codeResent = resend;
          _codeController.clear();
        });
      }
    } on ApiException catch (error) {
      if (mounted) {
        if (error.statusCode == 409) {
          // Already registered: guidance, not an error, and the
          // log-in route below is the way forward.
          setState(() => _alreadyRegistered = true);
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

  Future<void> _createAccount() async {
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
      final AuthSession session = await widget.authGateway.signup(
        name: _nameController.text.trim(),
        email: _email,
        code: _codeController.text,
      );
      if (mounted) {
        widget.onSignup(session);
      }
    } on ApiException catch (error) {
      if (mounted) {
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        showErrorPopup(context, 'Signup failed. Try again.');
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
      title: 'Create account',
      body: 'Sign up with your name and email. We email you a 6-digit code; enter it and your account is created and signed in.',
      onBack: widget.onBack,
      icon: Icons.person_add_outlined,
      child: Form(
        key: _formKey,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: <Widget>[
            if (!_codeStep) ...<Widget>[
              Text('Name', style: Theme.of(context).textTheme.labelMedium),
              const SizedBox(height: 8),
              TextFormField(
                controller: _nameController,
                textInputAction: TextInputAction.next,
                autofillHints: const <String>[AutofillHints.name],
                style: const TextStyle(color: AppColors.text, fontSize: 16),
                decoration: AppInput.decoration(
                  label: 'Name',
                  hint: 'Your name',
                  icon: Icons.person_outline,
                ),
                validator: (String? value) {
                  if ((value?.trim() ?? '').isEmpty) {
                    return 'Enter your name.';
                  }
                  return null;
                },
              ),
              const SizedBox(height: 18),
              Text('Email', style: Theme.of(context).textTheme.labelMedium),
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
              if (_alreadyRegistered) ...<Widget>[
                const SizedBox(height: 14),
                const Text(
                  'That email already has an account. Log in instead: tap "Already have an account? Log in" below and we will email you a sign-in code.',
                  textAlign: TextAlign.center,
                  style: TextStyle(color: AppColors.warn, fontSize: 13, height: 1.5),
                ),
              ],
              const SizedBox(height: 18),
              const Divider(height: 1),
              const SizedBox(height: 8),
              TextButton.icon(
                onPressed: widget.onBackToLogin,
                icon: const Icon(Icons.login_outlined, size: 19),
                label: const Text('Already have an account? Log in'),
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
                onFieldSubmitted: (_) => _createAccount(),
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
                onPressed: (_submitting || !_canCreateAccount)
                    ? null
                    : _createAccount,
                child: _submitting
                    ? const SizedBox(
                        width: 21,
                        height: 21,
                        child: CircularProgressIndicator(strokeWidth: 2.4),
                      )
                    : const Text('Create account'),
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
