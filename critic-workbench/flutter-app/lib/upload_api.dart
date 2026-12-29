import 'dart:convert';

import 'package:http/http.dart' as http;

import 'api/api_client.dart';
import 'api/token_store.dart';
import 'upload_models.dart';
import 'upload_picker.dart';

// Client for the gated ingest endpoints (PLAN S12). It mirrors ApiClient
// deliberately: same origin resolution against Uri.base, same bearer
// token seam, same error wording, so both halves of the app fail the
// same way. Uploading stages a file outside Cortex; only the gate can
// promote it, and this client exposes no promote or override call.
class UploadApi {
  UploadApi(this.tokenStore, {http.Client? httpClient})
      : _httpClient = httpClient ?? http.Client();

  final TokenStore tokenStore;
  final http.Client _httpClient;

  Future<List<StagedUpload>> listUploads() async {
    final http.Response response = await _send(
      () => _httpClient.get(_uri('/api/uploads'), headers: _authHeaders()),
      action: 'load staged uploads',
    );
    _throwForStatus(response, action: 'load staged uploads', authRequest: true);
    return _decodeItems(response.body);
  }

  // POST /api/uploads accepts one or more files in a single multipart
  // form. Every file part uses the field name "files". The response is
  // the staged items the server created, in the same shape as the list.
  Future<List<StagedUpload>> uploadFiles(List<PickedUploadFile> files) async {
    if (files.isEmpty) {
      return const <StagedUpload>[];
    }
    final http.MultipartRequest request =
        http.MultipartRequest('POST', _uri('/api/uploads'));
    request.headers.addAll(_authHeaders());
    for (final PickedUploadFile file in files) {
      request.files.add(
        http.MultipartFile.fromBytes(
          'files',
          file.bytes,
          filename: file.name,
        ),
      );
    }
    final http.StreamedResponse streamed;
    try {
      streamed = await _httpClient.send(request);
    } on http.ClientException {
      throw const ApiException(
        'Could not reach the server to upload files for staging.',
      );
    }
    final http.Response response = await http.Response.fromStream(streamed);
    _throwForStatus(
      response,
      action: 'upload files for staging',
      authRequest: true,
    );
    return _decodeItems(response.body);
  }

  // Sends one staged upload to the five-critic gate. The verdict belongs
  // to the server; the caller refreshes the list to see it. When the
  // panel is not configured (no MiMo key), the server answers 503 and
  // the upload stays staged, unjudged; the ApiException then carries
  // the server's words and the 503 status so the screen can present
  // that as the calm offline state it is.
  Future<void> submitUpload(String id) async {
    final Uri uri = _uri('/api/uploads/${Uri.encodeComponent(id)}/submit');
    final http.Response response = await _send(
      () => _httpClient.post(uri, headers: _authHeaders()),
      action: 'send the upload to the gate',
    );
    _throwForStatus(
      response,
      action: 'send the upload to the gate',
      authRequest: true,
    );
  }

  Map<String, String> _authHeaders() {
    final String token = tokenStore.token ?? '';
    if (token.isEmpty) {
      // The session vanished under an authenticated call; expire it
      // through the shared seam so the app routes to login.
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

  // The contract returns the caller's staged items. Accept the bare list
  // and the wrapped shapes ({"uploads": [...]} or {"items": [...]}) so
  // the screen does not break on an envelope choice.
  List<StagedUpload> _decodeItems(String body) {
    final Object? decoded = jsonDecode(body);
    Object? rawList;
    if (decoded is List<dynamic>) {
      rawList = decoded;
    } else if (decoded is Map<String, dynamic>) {
      rawList = decoded['uploads'] ?? decoded['items'];
      if (rawList == null) {
        return const <StagedUpload>[];
      }
    } else {
      throw const FormatException('Expected a JSON list of uploads.');
    }
    if (rawList is! List<dynamic>) {
      throw const FormatException('The server returned an invalid upload list.');
    }
    return rawList
        .whereType<Map<String, dynamic>>()
        .map(StagedUpload.fromJson)
        .toList(growable: false);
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
        // An authenticated call was refused: the session is over,
        // and the app hears it through the token store.
        tokenStore.expireSession();
      }
      throw ApiException(
        authRequest
            ? 'Your session is invalid or expired. Log in again.'
            : 'Invalid credentials.',
        statusCode: 401,
      );
    }
    // The uploads backend answers failures with plain-words bodies
    // (http.Error), so carry the server's own words when it sent any
    // instead of inventing a generic line. The status code rides
    // along untouched so callers can special-case states like the
    // offline panel (503) without parsing the message.
    final String detail = _serverDetail(response.body);
    if (response.statusCode == 403) {
      throw ApiException(
        detail.isEmpty ? 'The server refused to $action.' : detail,
        statusCode: 403,
      );
    }
    if (response.statusCode == 404) {
      throw ApiException(
        detail.isEmpty
            ? 'The server could not find the resource needed to $action.'
            : detail,
        statusCode: 404,
      );
    }
    if (response.statusCode == 400 && detail.isEmpty) {
      throw ApiException(
        'The server rejected the request to $action.',
        statusCode: 400,
      );
    }
    if (detail.isNotEmpty) {
      throw ApiException(detail, statusCode: response.statusCode);
    }
    throw ApiException(
      'The server returned ${response.statusCode} while trying to $action.',
      statusCode: response.statusCode,
    );
  }

  // Extracts the server's plain-words error text. The uploads backend
  // uses http.Error (plain text); a JSON {"error": ...} body is also
  // understood so an envelope change cannot leak raw JSON into the UI.
  String _serverDetail(String body) {
    final String trimmed = body.trim();
    if (trimmed.startsWith('{')) {
      try {
        final Object? decoded = jsonDecode(trimmed);
        if (decoded is Map<String, dynamic>) {
          final Object? error = decoded['error'];
          if (error is String && error.trim().isNotEmpty) {
            return error.trim();
          }
          if (error is Map<String, dynamic>) {
            final Object? message = error['message'];
            if (message is String && message.trim().isNotEmpty) {
              return message.trim();
            }
          }
        }
      } on FormatException {
        // Not JSON after all; fall through to the plain-text reading.
      }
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
