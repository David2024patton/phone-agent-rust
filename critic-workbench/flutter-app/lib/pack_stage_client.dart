// Pack stage API client: the HTTP half of the pack stage
// surface. It deliberately mirrors DashboardApi: same
// Uri.base resolution, same Bearer token from the shared
// TokenStore, same ApiException type and error wording, so
// behavior stays consistent across sections. The workbench
// shell builds one of these over its shared token store and
// passes it into PackStageScreen. The models it returns live
// in pack_stage_models.dart; this library is web-shaped (it
// authenticates through the browser session store), so VM
// tests import the models directly instead of this client.
//
// Every door here is admin-only on the server. The screen
// gates on the session role before calling, so a refusal
// from one of these calls means the server disagreed with
// the role the app was handed, and the error popup says so
// in the usual wording.
import 'dart:convert';

import 'package:http/http.dart' as http;

import 'api/api_client.dart';
import 'api/token_store.dart';
import 'pack_stage_models.dart';

class PackStageApi {
  PackStageApi({required this.tokenStore, http.Client? httpClient})
      : _httpClient = httpClient ?? http.Client();

  final TokenStore tokenStore;
  final http.Client _httpClient;

  // The judge shelf (Lane A): the fitted judges and the
  // pack tools readiness flag.
  Future<PackShelf> fetchShelf() async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri('/api/admin/judge-fits'),
        headers: _authHeaders(),
      ),
      action: 'load the judge shelf',
    );
    _throwForStatus(response, action: 'load the judge shelf');
    return PackShelf.fromJson(_decodeObject(response.body));
  }

  // The calibration list (Lane C): every recorded verdict
  // and the gate's readiness flag.
  Future<PackCalibrationList> fetchCalibrations() async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri('/api/admin/pack-calibrations'),
        headers: _authHeaders(),
      ),
      action: 'load the pack calibrations',
    );
    _throwForStatus(response, action: 'load the pack calibrations');
    return PackCalibrationList.fromJson(_decodeObject(response.body));
  }

  // The pack pipeline switch posture (Lane D).
  Future<PackPipelineState> fetchPackPipeline() async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri('/api/admin/pack-pipeline'),
        headers: _authHeaders(),
      ),
      action: 'load the pack pipeline state',
    );
    _throwForStatus(response, action: 'load the pack pipeline state');
    return PackPipelineState.fromJson(_decodeObject(response.body));
  }

  // The sandbox stage switch posture (Lane F).
  Future<SandboxStageState> fetchSandboxStage() async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri('/api/admin/sandbox-stage'),
        headers: _authHeaders(),
      ),
      action: 'load the sandbox stage state',
    );
    _throwForStatus(response, action: 'load the sandbox stage state');
    return SandboxStageState.fromJson(_decodeObject(response.body));
  }

  // One bundle's manifest (Lane B), read by id. There is no
  // bundle list door; the calibration rows name the ids
  // this is called with.
  Future<PackBundleManifest> fetchBundle(String id) async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri('/api/admin/pack-bundles/${Uri.encodeComponent(id)}'),
        headers: _authHeaders(),
      ),
      action: 'load the pack bundle',
    );
    _throwForStatus(response, action: 'load the pack bundle');
    return PackBundleManifest.fromJson(_decodeObject(response.body));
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
      // the session; the app hears it through the token store.
      tokenStore.expireSession();
      throw ApiException(
        'Your session is invalid or expired. Log in again.',
        statusCode: response.statusCode,
      );
    }
    throw ApiException(
      'The server returned ${response.statusCode} while trying to $action.',
      statusCode: response.statusCode,
    );
  }
}
