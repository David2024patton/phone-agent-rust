import 'dart:async';
import 'dart:html' as html;

import 'package:flutter/foundation.dart';

import 'models.dart';

// One seam owns persistence so screens never touch browser storage directly.
// The in-memory values keep the store usable during the first frame and in
// environments where browser storage is unavailable. The same seam owns
// session expiry: every API client holds this one instance, so a 401
// anywhere expires the session here and the app hears it once through
// [sessionExpired] and routes to login.
class TokenStore {
  TokenStore() {
    if (kIsWeb) {
      _token = _read(_tokenKey);
      final String id = _read(_userIdKey) ?? '';
      final String owner = _read(_ownerKey) ?? '';
      final String email = _read(_emailKey) ?? '';
      final String role = _read(_roleKey) ?? '';
      if (id.isNotEmpty && email.isNotEmpty) {
        _profile = UserProfile(id: id, owner: owner, email: email, role: role);
      }
      final String expires = _read(_expiresKey) ?? '';
      _expiresAt = DateTime.tryParse(expires);
    }
  }

  static const String _tokenKey = 'ccw.session.token';
  static const String _userIdKey = 'ccw.session.user_id';
  static const String _ownerKey = 'ccw.session.owner';
  static const String _emailKey = 'ccw.session.email';
  static const String _roleKey = 'ccw.session.role';
  static const String _expiresKey = 'ccw.session.expires_at';

  final Map<String, String> _memory = <String, String>{};
  final StreamController<void> _sessionExpiredController =
      StreamController<void>.broadcast();
  String? _token;
  UserProfile? _profile;
  DateTime? _expiresAt;
  bool _expiryEmitted = false;

  String? get token => _token;
  UserProfile? get profile => _profile;
  DateTime? get expiresAt => _expiresAt;
  bool get hasToken => _token != null && _token!.isNotEmpty;

  /// Whether the stored session's expiry is in the past. A session
  /// with no recorded expiry is not expired.
  bool get isExpired {
    final DateTime? expiry = _expiresAt;
    return expiry != null && !expiry.isAfter(DateTime.now());
  }

  /// Fires once when the session is expired through [expireSession].
  /// Broadcast, so the app shell can listen for the life of the app
  /// and a late listener simply misses a past event.
  Stream<void> get sessionExpired => _sessionExpiredController.stream;

  /// Ends the session because it expired or was refused: clears the
  /// stored session, then notifies [sessionExpired] listeners. The
  /// notification fires at most once until the next [saveSession],
  /// so a burst of 401s from parallel calls routes to login once.
  void expireSession() {
    clear();
    if (_expiryEmitted) {
      return;
    }
    _expiryEmitted = true;
    _sessionExpiredController.add(null);
  }

  void saveSession(AuthSession session) {
    _expiryEmitted = false;
    _token = session.token;
    _profile = session.user;
    _expiresAt = session.expiresAt;
    _write(_tokenKey, session.token);
    _write(_userIdKey, session.user.id);
    _write(_ownerKey, session.user.owner);
    _write(_emailKey, session.user.email);
    _write(_roleKey, session.user.role);
    _write(_expiresKey, session.expiresAt?.toIso8601String() ?? '');
  }

  void saveToken(String token) {
    _expiryEmitted = false;
    _token = token;
    _write(_tokenKey, token);
  }

  void clear() {
    _token = null;
    _profile = null;
    _expiresAt = null;
    _remove(_tokenKey);
    _remove(_userIdKey);
    _remove(_ownerKey);
    _remove(_emailKey);
    _remove(_roleKey);
    _remove(_expiresKey);
  }

  String? _read(String key) {
    if (kIsWeb) {
      try {
        return html.window.localStorage[key];
      } catch (_) {
        return _memory[key];
      }
    }
    return _memory[key];
  }

  void _write(String key, String value) {
    _memory[key] = value;
    if (kIsWeb) {
      try {
        html.window.localStorage[key] = value;
      } catch (_) {
        // The memory copy is sufficient for the current app session.
      }
    }
  }

  void _remove(String key) {
    _memory.remove(key);
    if (kIsWeb) {
      try {
        html.window.localStorage.remove(key);
      } catch (_) {
        // Clearing the in-memory copy still signs the app out.
      }
    }
  }
}
