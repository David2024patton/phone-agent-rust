import 'dart:convert';

import 'package:http/http.dart' as http;

import 'api/api_client.dart';
import 'api/token_store.dart';

// Data layer for the Cortex tab and the shell panel chip. It follows the
// ApiClient pattern (same-origin URIs resolved against Uri.base, bearer
// token from the TokenStore, typed records out of decoded JSON) so the
// search surface behaves exactly like the Keys surface, without widening
// the shared client that other screens own.

// One chunk of knowledge as Cortex returns it. The trust state rides with
// the chunk and decides how the UI is allowed to present it: only
// verified_source and proven_working may be shown as established, every
// other state (including an unrecognized one) is not verified.
class CortexChunk {
  const CortexChunk({
    required this.text,
    required this.source,
    required this.trust,
    required this.owner,
  });

  final String text;
  final String source;
  final String trust;
  final String owner;

  bool get isVerified =>
      trust == 'verified_source' || trust == 'proven_working';

  bool get isAiGenerated => trust == 'ai_generated_unverified';

  factory CortexChunk.fromJson(Map<String, dynamic> json) {
    return CortexChunk(
      text: _stringValue(json, 'text'),
      source: _stringValue(json, 'source'),
      trust: _stringValue(json, 'trust'),
      owner: _stringValue(json, 'owner'),
    );
  }
}

// Panel configuration as the workbench reports it: whether the critic
// panel has an API key configured, and which model it would run.
class PanelStatus {
  const PanelStatus({required this.configured, required this.model});

  final bool configured;
  final String model;

  factory PanelStatus.fromJson(Map<String, dynamic> json) {
    // panel_configured is the field (API contracts lane
    // item 33); the "configured" alias that rode along for one
    // release was removed server and client as shim S2 of
    // Lane 8.
    final Object? configured = json['panel_configured'];
    return PanelStatus(
      configured: configured is bool ? configured : false,
      model: _stringValue(json, 'model'),
    );
  }
}

class CortexApi {
  CortexApi(this.tokenStore, {http.Client? httpClient})
      : _httpClient = httpClient ?? http.Client();

  final TokenStore tokenStore;
  final http.Client _httpClient;

  // Message used for every "Cortex itself did not answer" failure, so the
  // screen can present one honest unreachable state with a retry.
  static const String unreachableMessage =
      'Cortex search is unreachable right now.';

  Future<List<CortexChunk>> searchCortex(String query) async {
    final Uri uri = _uri('/api/cortex/search').replace(
      queryParameters: <String, String>{'q': query},
    );
    final http.Response response;
    try {
      response = await _httpClient.get(uri, headers: _authHeaders());
    } on http.ClientException {
      throw const ApiException(unreachableMessage, statusCode: 502);
    }
    if (response.statusCode == 502 || response.statusCode == 503) {
      throw ApiException(
        unreachableMessage,
        statusCode: response.statusCode,
      );
    }
    _throwForStatus(response, action: 'search Cortex');
    final Map<String, dynamic> decoded;
    try {
      decoded = _decodeObject(response.body);
    } on FormatException {
      throw const ApiException(
        'The server returned an unreadable search response.',
      );
    }
    final Object? rawChunks = decoded['chunks'];
    if (rawChunks == null) {
      return const <CortexChunk>[];
    }
    if (rawChunks is! List<dynamic>) {
      throw const ApiException('The server returned an invalid chunk list.');
    }
    return rawChunks
        .whereType<Map<String, dynamic>>()
        .map(CortexChunk.fromJson)
        .toList(growable: false);
  }

  Future<PanelStatus> panelStatus() async {
    final http.Response response;
    try {
      response = await _httpClient.get(
        _uri('/api/panel/status'),
        headers: _authHeaders(),
      );
    } on http.ClientException {
      throw const ApiException('Panel status could not be loaded.');
    }
    _throwForStatus(response, action: 'load panel status');
    try {
      return PanelStatus.fromJson(_decodeObject(response.body));
    } on FormatException {
      throw const ApiException(
        'The server returned an unreadable panel status.',
      );
    }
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

  Map<String, dynamic> _decodeObject(String body) {
    final Object? decoded = jsonDecode(body);
    if (decoded is Map<String, dynamic>) {
      return decoded;
    }
    throw const FormatException('Expected a JSON object.');
  }

  void _throwForStatus(http.Response response, {required String action}) {
    if (response.statusCode >= 200 && response.statusCode < 300) {
      return;
    }
    if (response.statusCode == 401) {
      // Every call in this client is authenticated, so a 401 ends
      // the session; the app hears it through the token store. This
      // also covers the panel status chip, which reads through
      // panelStatus.
      tokenStore.expireSession();
      throw const ApiException(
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
    throw ApiException(
      'The server returned ${response.statusCode} while trying to $action.',
      statusCode: response.statusCode,
    );
  }
}

String _stringValue(Map<String, dynamic> json, String key) {
  final Object? value = json[key];
  return value is String ? value : '';
}
