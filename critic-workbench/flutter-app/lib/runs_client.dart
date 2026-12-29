// Runs API client: the HTTP half of the runs API. It deliberately
// mirrors ApiClient: same Uri.base resolution, same Bearer header
// from TokenStore, same ApiException type and error wording, so
// behavior stays consistent across tabs. The workbench shell
// builds one of these over its shared token store and passes it
// into RunsScreen; used standalone, the screen falls back to
// building one over a fresh TokenStore, which rehydrates the same
// session from browser storage. The models it returns live in
// run_models.dart; this library is web-shaped (it authenticates
// through the browser session store), so VM tests import the
// models directly instead of this client.
import 'dart:convert';
import 'dart:typed_data';

import 'package:http/http.dart' as http;

import 'api/api_client.dart';
import 'run_export_types.dart';
import 'run_models.dart';
import 'api/token_store.dart';

class RunsApiClient implements RunsExportClient {
  RunsApiClient({TokenStore? tokenStore, http.Client? httpClient})
      : _tokenStore = tokenStore ?? TokenStore(),
        _httpClient = httpClient ?? http.Client();

  final TokenStore _tokenStore;
  final http.Client _httpClient;

  bool get isOwnerOrAdmin {
    final String role = (_tokenStore.profile?.role ?? '').trim().toLowerCase();
    return role == 'admin' || role == 'owner';
  }

  Future<List<RunRecord>> listRuns() async {
    final http.Response response = await _send(
      () => _httpClient.get(_uri('/api/runs'), headers: _authHeaders()),
      action: 'load runs',
    );
    _throwForStatus(response, action: 'load runs');
    final Object? decoded = jsonDecode(response.body);
    final Object? rawRuns = decoded is Map<String, dynamic>
        ? (decoded['runs'] ?? decoded['Runs'])
        : decoded;
    if (rawRuns == null) {
      return const <RunRecord>[];
    }
    if (rawRuns is! List<dynamic>) {
      throw const ApiException('The server returned an invalid run list.');
    }
    return rawRuns
        .whereType<Map<String, dynamic>>()
        .map(RunRecord.fromJson)
        .toList(growable: false);
  }

  Future<RunRecord> createRun({
    required String sourceType,
    required String source,
    int? prNumber,
    String? baseRef,
    String? headRef,
    String? mode,
    String? depth,
  }) async {
    final http.Response response = await _send(
      () => _httpClient.post(
        _uri('/api/runs'),
        headers: _authHeaders(contentType: true),
        body: jsonEncode(<String, Object>{
          'source_type': sourceType,
          'source': source.trim(),
          if (prNumber != null && prNumber > 0) 'pr_number': prNumber,
          if (baseRef != null && baseRef.trim().isNotEmpty)
            'base_ref': baseRef.trim(),
          if (headRef != null && headRef.trim().isNotEmpty)
            'head_ref': headRef.trim(),
          if (mode != null && mode.trim().isNotEmpty) 'mode': mode.trim(),
          if (depth != null && depth.trim().isNotEmpty) 'depth': depth.trim(),
        }),
      ),
      action: 'start the run',
    );
    _throwForStatus(response, action: 'start the run');
    return RunRecord.fromJson(_decodeObject(response.body));
  }

  Future<RunDetail> getRun(String id) async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri('/api/runs/${Uri.encodeComponent(id)}'),
        headers: _authHeaders(),
      ),
      action: 'load the run',
    );
    _throwForStatus(response, action: 'load the run');
    return RunDetail.fromJson(_decodeObject(response.body));
  }

  Future<RunLogsPayload> getRunLogs(String id) async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri('/api/runs/${Uri.encodeComponent(id)}/logs'),
        headers: _authHeaders(),
      ),
      action: 'load run logs',
    );
    _throwForStatus(response, action: 'load run logs');
    return RunLogsPayload.fromJson(_decodeObject(response.body));
  }

  // The run's live walk record: status, the URL the walker landed
  // on, the page title, and the captured viewports.
  Future<RunWalk> getScreenshots(String id) async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri('/api/runs/${Uri.encodeComponent(id)}/screenshots'),
        headers: _authHeaders(),
      ),
      action: 'load the screenshots',
    );
    _throwForStatus(response, action: 'load the screenshots');
    return RunWalk.fromJson(_decodeObject(response.body));
  }

  // One screenshot's PNG bytes. Like the export call this returns
  // raw bytes under the Bearer header; a plain image URL cannot
  // carry the header, so the detail view renders from memory.
  Future<Uint8List> getScreenshot(String id, String name) async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri(
          '/api/runs/${Uri.encodeComponent(id)}/screenshots/${Uri.encodeComponent(name)}',
        ),
        headers: _authHeaders(),
      ),
      action: 'load a screenshot',
    );
    _throwForStatus(response, action: 'load a screenshot');
    return response.bodyBytes;
  }

  // Export returns raw bytes (the PDF format is binary), so this bypasses
  // the JSON decoding used by the other calls.
  Future<List<int>> exportRun(String id, String format) async {
    final Uri uri = _uri('/api/runs/${Uri.encodeComponent(id)}/export')
        .replace(queryParameters: <String, String>{'format': format});
    final http.Response response = await _send(
      () => _httpClient.get(uri, headers: _authHeaders()),
      action: 'export the run',
    );
    _throwForStatus(response, action: 'export the run');
    return response.bodyBytes;
  }

  Map<String, String> _authHeaders({bool contentType = false}) {
    final String token = _tokenStore.token ?? '';
    if (token.isEmpty) {
      // The session vanished under an authenticated call; expire it
      // through the shared seam so the app routes to login.
      _tokenStore.expireSession();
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
      throw ApiException(
        'The server response could not be read while trying to $action.',
      );
    }
  }

  Map<String, dynamic> _decodeObject(String body) {
    final Object? decoded = jsonDecode(body);
    if (decoded is Map<String, dynamic>) {
      return decoded;
    }
    throw const FormatException('Expected a JSON object.');
  }

  // Mirrors ApiClient._throwForStatus so run errors read the same as key
  // errors everywhere in the app.
  void _throwForStatus(http.Response response, {required String action}) {
    if (response.statusCode >= 200 && response.statusCode < 300) {
      return;
    }
    if (response.statusCode == 401) {
      // Every call in this client is authenticated, so a 401 ends
      // the session; the app hears it through the token store.
      _tokenStore.expireSession();
      throw ApiException(
        'Your session is invalid or expired. Log in again.',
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

