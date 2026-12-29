import 'dart:async';
import 'dart:convert';

import 'package:http/http.dart' as http;

import 'auth_gateway.dart';
import 'models.dart';
import 'token_store.dart';

// ApiException and SetupClosedException are defined with the auth
// seams (auth_gateway.dart), which stay free of browser imports
// for testability; re-exported here so existing imports of this
// file keep resolving them.
export 'auth_gateway.dart' show ApiException, SetupClosedException;

// The UI and API ship from one origin in production. Resolving against
// Uri.base keeps the same client correct behind the public domain and a
// local development address.
class ApiClient implements AuthGateway, SetupGateway {
  ApiClient(this.tokenStore, {http.Client? httpClient})
      : _httpClient = httpClient ?? http.Client();

  final TokenStore tokenStore;
  final http.Client _httpClient;

  // The code-request and code-verify calls below are all
  // unauthenticated: none sends the session header and none passes
  // authRequest to _throwForStatus, so a refused code can never
  // expire an existing session through the shared seam.

  @override
  Future<void> requestLoginCode({required String email}) async {
    final http.Response response = await _send(
      () => _httpClient.post(
        _uri('/api/login/code'),
        headers: const <String, String>{'Content-Type': 'application/json'},
        body: jsonEncode(<String, String>{'email': email.trim()}),
      ),
      action: 'send the sign-in code',
    );
    _throwForStatus(response, action: 'send the sign-in code');
  }

  @override
  Future<AuthSession> login({
    required String email,
    required String code,
  }) async {
    final http.Response response = await _send(
      () => _httpClient.post(
        _uri('/api/login'),
        headers: const <String, String>{'Content-Type': 'application/json'},
        body: jsonEncode(<String, String>{
          'email': email.trim(),
          'code': code.trim(),
        }),
      ),
      action: 'log in',
    );
    if (response.statusCode == 401) {
      throw const ApiException(
        'Invalid code. Check the code and try again.',
        statusCode: 401,
      );
    }
    _throwForStatus(response, action: 'log in');
    return _sessionFrom(response);
  }

  @override
  Future<void> requestSignupCode({required String email}) async {
    final http.Response response = await _send(
      () => _httpClient.post(
        _uri('/api/signup/code'),
        headers: const <String, String>{'Content-Type': 'application/json'},
        body: jsonEncode(<String, String>{'email': email.trim()}),
      ),
      action: 'send the signup code',
    );
    _throwForStatus(response, action: 'send the signup code');
  }

  @override
  Future<AuthSession> signup({
    required String name,
    required String email,
    required String code,
  }) async {
    final http.Response response = await _send(
      () => _httpClient.post(
        _uri('/api/signup'),
        headers: const <String, String>{'Content-Type': 'application/json'},
        body: jsonEncode(<String, String>{
          'name': name.trim(),
          'email': email.trim(),
          'code': code.trim(),
        }),
      ),
      action: 'sign up',
    );
    if (response.statusCode == 401) {
      throw const ApiException(
        'Invalid code. Check the code and try again.',
        statusCode: 401,
      );
    }
    _throwForStatus(response, action: 'sign up');
    return _sessionFrom(response);
  }

  // Decodes a session body, refuses an empty token, and saves the
  // session to the shared store: one shape for login and signup,
  // so both land the user signed in the same way.
  AuthSession _sessionFrom(http.Response response) {
    final Map<String, dynamic> decoded = _decodeObject(response.body);
    final AuthSession session = AuthSession.fromJson(decoded);
    if (session.token.isEmpty) {
      throw const ApiException('The server returned an empty session token.');
    }
    tokenStore.saveSession(session);
    return session;
  }

  @override
  Future<bool> setupStatus() async {
    final http.Response response = await _send(
      () => _httpClient.get(_uri('/api/setup/status')),
      action: 'check setup',
    );
    if (response.statusCode == 200) {
      final Object? decoded = jsonDecode(response.body);
      if (decoded is Map<String, dynamic>) {
        return decoded['open'] == true;
      }
      return true;
    }
    if (response.statusCode == 403 || response.statusCode == 404) {
      return false;
    }
    throw ApiException(
      'Setup status could not be confirmed (${response.statusCode}).',
      statusCode: response.statusCode,
    );
  }

  // The two setup calls below post form fields, not JSON: the
  // /setup endpoint is shared with the server-rendered setup
  // pages. Both are unauthenticated and pass no authRequest, for
  // the same reason as the code sign-in calls above. Step 2 sets
  // a session cookie for the plain browser flow; the app ignores
  // it and the new admin signs in with a login code afterwards.

  @override
  Future<void> requestSetupCode({required String email}) async {
    final http.Response response = await _send(
      () => _httpClient.post(
        _uri('/setup'),
        body: <String, String>{'email': email.trim()},
      ),
      action: 'send the setup code',
    );
    if (response.statusCode == 403 || response.statusCode == 404) {
      throw const SetupClosedException();
    }
    _throwForStatus(response, action: 'send the setup code');
  }

  @override
  Future<void> createAdmin({
    required String email,
    required String code,
  }) async {
    final http.Response response = await _send(
      () => _httpClient.post(
        _uri('/setup'),
        body: <String, String>{
          'email': email.trim(),
          'code': code.trim(),
        },
      ),
      action: 'create the admin account',
    );
    if (response.statusCode == 403 || response.statusCode == 404) {
      throw const SetupClosedException();
    }
    if (response.statusCode == 401) {
      throw const ApiException(
        'Invalid code. Check the code and try again.',
        statusCode: 401,
      );
    }
    _throwForStatus(response, action: 'create the admin account');
  }

  Future<List<ApiKeyRecord>> listKeys() async {
    final http.Response response = await _send(
      () => _httpClient.get(_uri('/api/keys'), headers: _authHeaders()),
      action: 'load API keys',
    );
    _throwForStatus(response, action: 'load API keys', authRequest: true);
    final Map<String, dynamic> decoded = _decodeObject(response.body);
    final Object? rawKeys = decoded['keys'];
    if (rawKeys == null) {
      return const <ApiKeyRecord>[];
    }
    if (rawKeys is! List<dynamic>) {
      throw const ApiException('The server returned an invalid key list.');
    }
    return rawKeys
        .whereType<Map<String, dynamic>>()
        .map(ApiKeyRecord.fromJson)
        .toList(growable: false);
  }

  Future<CreatedApiKey> createKey(String name) async {
    final http.Response response = await _send(
      () => _httpClient.post(
        _uri('/api/keys'),
        headers: _authHeaders(contentType: true),
        body: jsonEncode(<String, String>{'name': name.trim()}),
      ),
      action: 'create an API key',
    );
    _throwForStatus(response, action: 'create an API key', authRequest: true);
    final CreatedApiKey created =
        CreatedApiKey.fromJson(_decodeObject(response.body));
    if (created.plaintext.isEmpty) {
      throw const ApiException('The server did not return the new key.');
    }
    return created;
  }

  Future<void> revokeKey(String id) async {
    // The key id rides the path (DELETE /api/keys/{id}); the
    // server keeps the old ?id= query form as a one-release
    // alias, but this client sends the path form.
    final Uri uri = _uri('/api/keys/${Uri.encodeComponent(id)}');
    final http.Response response = await _send(
      () => _httpClient.delete(uri, headers: _authHeaders()),
      action: 'revoke the API key',
    );
    _throwForStatus(response, action: 'revoke the API key', authRequest: true);
  }

  /// Ends the server session (POST /api/logout) on a best-effort
  /// basis. The caller clears the local store regardless, so a
  /// network failure here never traps the user: the worst case is
  /// a server session that expires on its own at the TTL. This
  /// call deliberately skips _authHeaders and _throwForStatus: a
  /// refused logout (the session already ended server-side) is
  /// the same end state the user asked for.
  Future<void> logout() async {
    final String token = tokenStore.token ?? '';
    if (token.isEmpty) {
      return;
    }
    try {
      await _httpClient.post(
        _uri('/api/logout'),
        headers: <String, String>{'Authorization': 'Bearer $token'},
      );
    } catch (_) {
      // Best effort by design; see above.
    }
  }

  /// The full local sign-out: revoke the server session, then
  /// clear the local store. The order is the contract: logout()
  /// reads the token from the store when it is called, so the
  /// revocation must be started while the token is still stored;
  /// clearing first would leave nothing to revoke and the copied
  /// token valid until its TTL. The revocation is fire-and-forget
  /// (it is best effort inside logout()); the clear happens
  /// immediately after, without waiting on the network. This is
  /// the one sign-out path the app uses, and the logout tests pin
  /// the ordering here (security gate round 2, finding 5).
  void signOut() {
    unawaited(logout());
    tokenStore.clear();
  }

  Map<String, String> _authHeaders({bool contentType = false}) {
    final String token = tokenStore.token ?? '';
    if (token.isEmpty) {
      // The session vanished under an authenticated call. Expire it
      // through the shared seam so the app routes to login.
      tokenStore.expireSession();
      throw const ApiException(
        'You are signed out. Log in again to continue.',
        statusCode: 401,
      );
    }
    return <String, String>{
      'Authorization': 'Bearer $token',
      if (contentType) 'Content-Type': 'application/json',
    };
  }

  Uri _uri(String path) => Uri.base.resolve(path);

  Future<http.Response> _send(
    Future<http.Response> Function() request, {
    required String action,
  }) async {
    try {
      return await request();
    } on http.ClientException {
      throw ApiException('Could not reach the server to $action.');
    } on FormatException {
      throw ApiException('The server response could not be read while trying to $action.');
    }
  }

  Map<String, dynamic> _decodeObject(String body) {
    final Object? decoded = jsonDecode(body);
    if (decoded is Map<String, dynamic>) {
      return decoded;
    }
    throw const FormatException('Expected a JSON object.');
  }

  void _throwForStatus(
    http.Response response, {
    required String action,
    bool authRequest = false,
  }) {
    if (response.statusCode >= 200 && response.statusCode < 300) {
      return;
    }
    if (response.statusCode == 401) {
      if (authRequest) {
        // An authenticated call was refused: the session is over.
        // The login call itself never passes authRequest, so bad
        // credentials cannot trigger this.
        tokenStore.expireSession();
      }
      throw ApiException(
        authRequest
            ? 'Your session is invalid or expired. Log in again.'
            : 'Invalid credentials.',
        statusCode: 401,
      );
    }
    if (response.statusCode == 403) {
      throw ApiException(
        'The server refused to $action.',
        statusCode: 403,
      );
    }
    if (response.statusCode == 404) {
      throw ApiException(
        'The server could not find the resource needed to $action.',
        statusCode: 404,
      );
    }
    if (response.statusCode == 400) {
      final String detail = _contractMessage(response.body);
      throw ApiException(
        detail.isEmpty ? 'The server rejected the request to $action.' : detail,
        statusCode: 400,
      );
    }
    throw ApiException(
      'The server returned ${response.statusCode} while trying to $action.',
      statusCode: response.statusCode,
    );
  }

  // The API error contract (server release with Lane 7 item 32):
  // a refusal body is {"error": {"code", "message"}}. Read the
  // message out of that shape; anything else falls back to the
  // plain body reading.
  String _contractMessage(String body) {
    try {
      final Object? decoded = jsonDecode(body);
      if (decoded is Map<String, dynamic>) {
        final Object? error = decoded['error'];
        if (error is Map<String, dynamic>) {
          final Object? message = error['message'];
          if (message is String && message.trim().isNotEmpty) {
            return message.trim();
          }
        }
        if (error is String && error.trim().isNotEmpty) {
          return error.trim();
        }
      }
    } catch (_) {
      // Not JSON; fall through to the plain reading.
    }
    return _plainBody(body);
  }

  String _plainBody(String body) {
    final String text = body.replaceAll(RegExp(r'<[^>]*>'), ' ').trim();
    if (text.length <= 180) {
      return text;
    }
    return text.substring(0, 180).trim();
  }
}
