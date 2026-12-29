// The auth seams the login, signup, and setup screens depend on,
// plus the API error types, kept free of browser imports on
// purpose: screens that import only this file (and the models)
// can be widget tested on any platform, while the concrete client
// behind the seams (ApiClient) reaches the browser storage the
// session lives in.
//
// Sign-in is email plus a 6-digit code: one call asks the server
// to email a code, the second trades the code for a session. The
// code endpoints check membership openly (David's rule,
// 2026-10-31): the sign-in door answers 404 for an address with
// no account (sign up first) and the signup door 409 for one
// that already has an account (log in instead); a 200 always
// means a code really was emailed.
import 'models.dart';

class ApiException implements Exception {
  const ApiException(this.message, {this.statusCode});

  final String message;
  final int? statusCode;

  @override
  String toString() => message;
}

/// The four unauthenticated calls behind the code sign-in flow.
/// Implementations throw [ApiException] on failure. None of these
/// calls carries a session, and none of them may ever trip the
/// session-expiry path: a refused code is a form error, not the
/// end of a session.
abstract class AuthGateway {
  /// Asks the server to email a sign-in code to [email]. Throws
  /// an [ApiException] with statusCode 404 when the address has
  /// no account, and 429 when the code budget is spent.
  Future<void> requestLoginCode({required String email});

  /// Trades a sign-in [code] for a session. A wrong or expired
  /// code is refused with a generic 401.
  Future<AuthSession> login({required String email, required String code});

  /// Asks the server to email a signup code to [email]. Throws
  /// an [ApiException] with statusCode 409 when the address
  /// already has an account, and 429 when the code budget is
  /// spent.
  Future<void> requestSignupCode({required String email});

  /// Creates the account for [name] and [email] once the signup
  /// [code] checks out, and returns the new session.
  Future<AuthSession> signup({
    required String name,
    required String email,
    required String code,
  });
}

/// The first-run setup endpoint is closed, permanently: an
/// account already exists (or the route is gone). Screens answer
/// by showing the closed state rather than an error banner.
class SetupClosedException extends ApiException {
  const SetupClosedException() : super('Setup is closed.', statusCode: 403);
}

/// The first-run bootstrap seam: while the site has zero accounts,
/// /setup trades an email for a code, then the code for the first
/// admin account. The calls are form posts, not JSON, because the
/// same endpoint serves the server-rendered setup pages to a
/// browser with no app at all. Like the sign-in calls, none of
/// these carries a session and none may ever trip the
/// session-expiry path. The admin this flow creates signs in
/// afterwards with a login code like everyone else: the cookie
/// the endpoint sets for the plain browser flow is not the app
/// session, so step 2 returns nothing.
abstract class SetupGateway {
  /// Whether first-run setup is still open (no account exists).
  Future<bool> setupStatus();

  /// Step 1: asks the server to email a setup code to [email].
  /// Throws [SetupClosedException] when setup has closed.
  Future<void> requestSetupCode({required String email});

  /// Step 2: trades the setup [code] for the first admin account.
  /// A wrong or expired code is refused with a generic 401, and a
  /// closed setup with [SetupClosedException].
  Future<void> createAdmin({required String email, required String code});
}
