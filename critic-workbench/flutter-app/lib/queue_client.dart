// Review queue client (TODO T-H.23): the browser half of
// the queue surface. It deliberately mirrors RunsApiClient:
// same Uri.base resolution, same Bearer token from
// TokenStore, same ApiException type and error wording, so
// behavior stays consistent across tabs. The workbench
// shell builds one of these over its shared token store and
// passes it into QueueScreen; used standalone, the screen
// falls back to building one over a fresh TokenStore, which
// rehydrates the same session from browser storage. The
// models it returns live in queue_models.dart; this library
// is web-shaped (it authenticates through the browser
// session store), so VM tests import the models and widgets
// directly instead of this client.

import 'dart:async';
import 'dart:convert';

import 'package:http/http.dart' as http;

import 'api/api_client.dart';
import 'api/token_store.dart';
import 'queue_models.dart';
import 'run_models.dart';

class QueueApiClient {
  QueueApiClient({TokenStore? tokenStore, http.Client? httpClient})
      : tokenStore = tokenStore ?? TokenStore(),
        _http = httpClient ?? http.Client();

  final TokenStore tokenStore;
  final http.Client _http;

  Map<String, String> _authHeaders() {
    final String token = tokenStore.token ?? '';
    if (token.isEmpty) {
      // The session vanished under an authenticated call;
      // expire it through the shared seam so the app routes
      // to login.
      tokenStore.expireSession();
      throw const ApiException(
        'You are signed out. Log in again to continue.',
        statusCode: 401,
      );
    }
    return <String, String>{'Authorization': 'Bearer $token'};
  }

  Uri _uri(String path) => Uri.base.resolve(path);

  Future<http.Response> _send(
    Future<http.Response> Function() run, {
    required String action,
  }) async {
    try {
      return await run().timeout(const Duration(seconds: 30));
    } on TimeoutException {
      throw ApiException('The workbench did not answer in time while trying to $action.');
    } on ApiException {
      rethrow;
    } catch (error) {
      throw ApiException('Could not reach the workbench while trying to $action: $error');
    }
  }

  Never _throwForStatus(http.Response response, {required String action}) {
    final String detail = _errorDetail(response.body);
    switch (response.statusCode) {
      case 400:
        throw ApiException(
            detail.isEmpty ? 'The workbench rejected that $action.' : detail,
            statusCode: 400);
      case 401:
        throw ApiException(
            detail.isEmpty
                ? 'Your session has expired. Sign in again.'
                : detail,
            statusCode: 401);
      case 403:
        throw const ApiException('That account cannot do this.',
            statusCode: 403);
      case 404:
        throw ApiException(
            detail.isEmpty ? 'That $action target was not found.' : detail,
            statusCode: 404);
      case 429:
        throw ApiException(
            detail.isEmpty ? 'The review quota is used up for now.' : detail,
            statusCode: 429);
      default:
        throw ApiException(
            'The workbench answered ${response.statusCode} while trying to $action.',
            statusCode: response.statusCode);
    }
  }

  String _errorDetail(String body) {
    if (body.isEmpty) return '';
    try {
      final Object? decoded = jsonDecode(body);
      if (decoded is Map<String, dynamic>) {
        final Object? error = decoded['error'];
        if (error is String && error.isNotEmpty) return error;
        if (error is Map<String, dynamic>) {
          final Object? message = error['message'];
          if (message is String && message.isNotEmpty) return message;
        }
      }
    } catch (_) {
      // Not JSON; fall through to no detail.
    }
    return '';
  }

  Map<String, dynamic> _decodeObject(http.Response response, String action) {
    final Object? decoded = jsonDecode(response.body);
    if (decoded is Map<String, dynamic>) return decoded;
    throw ApiException('The workbench sent an unreadable $action answer.');
  }

  /// The owner's ranked review queue.
  Future<QueueSnapshot> fetchQueue() async {
    final http.Response response = await _send(
      () => _http.get(_uri('/api/queue'), headers: _authHeaders()),
      action: 'load the review queue',
    );
    if (response.statusCode != 200) {
      _throwForStatus(response, action: 'load the review queue');
    }
    return QueueSnapshot.fromJson(_decodeObject(response, 'queue'));
  }

  /// Starts (or re-checks) the diff review for a pending
  /// pull request through the server's validated creation
  /// path. Returns the created run.
  Future<RunRecord> startReview(String pendingId) async {
    final http.Response response = await _send(
      () => _http.post(
        _uri('/api/queue/$pendingId/start'),
        headers: _authHeaders(),
      ),
      action: 'start the review',
    );
    if (response.statusCode != 201 && response.statusCode != 200) {
      _throwForStatus(response, action: 'start the review');
    }
    return RunRecord.fromJson(_decodeObject(response, 'review start'));
  }

  /// Stamps a diff run seen: its queue card renders muted
  /// until a newer run replaces it.
  Future<void> markSeen(String runId) async {
    final http.Response response = await _send(
      () => _http.post(
        _uri('/api/queue/$runId/seen'),
        headers: _authHeaders(),
      ),
      action: 'mark the review seen',
    );
    if (response.statusCode != 200) {
      _throwForStatus(response, action: 'mark the review seen');
    }
  }
}
