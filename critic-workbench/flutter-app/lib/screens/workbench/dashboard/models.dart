// Dashboard models and API client: part of the dashboard
// library (modularity lane, Lane 8, Critic 8, record 65).
part of '../dashboard_screen.dart';

class WebsiteEntry {
  const WebsiteEntry({
    required this.domain,
    required this.firstSeen,
    required this.lastActivity,
    required this.runs,
    required this.uploads,
  });

  final String domain;
  final DateTime? firstSeen;
  final DateTime? lastActivity;
  final int runs;
  final int uploads;

  factory WebsiteEntry.fromJson(Map<String, dynamic> json) {
    return WebsiteEntry(
      domain: _stringValue(json, 'domain', fallbacks: <String>['host', 'url', 'site']),
      firstSeen: _dateValue(json, 'first_seen', fallbacks: <String>['firstSeen', 'created_at', 'first_activity']),
      lastActivity: _dateValue(json, 'last_activity', fallbacks: <String>['lastActivity', 'last_seen', 'updated_at']),
      runs: _intValue(json, 'runs', fallbacks: <String>['run_count', 'runs_count']),
      uploads: _intValue(json, 'uploads', fallbacks: <String>['upload_count', 'uploads_count']),
    );
  }
}

class ActivityEntry {
  const ActivityEntry({required this.kind, required this.detail, required this.at});

  final String kind;
  final String detail;
  final DateTime? at;

  factory ActivityEntry.fromJson(Map<String, dynamic> json) {
    return ActivityEntry(
      kind: _stringValue(json, 'kind', fallbacks: <String>['type', 'action', 'event']),
      detail: _stringValue(json, 'detail', fallbacks: <String>['message', 'description', 'summary']),
      at: _dateValue(json, 'at', fallbacks: <String>['created_at', 'timestamp', 'time']),
    );
  }
}

class DashboardData {
  const DashboardData({
    required this.name,
    required this.email,
    required this.role,
    required this.colorHex,
    required this.usageUsed,
    required this.usageLimit,
    required this.usageUnlimited,
    required this.websites,
    required this.activity,
  });

  final String name;
  final String email;
  final String role;
  final String colorHex;
  final int? usageUsed;
  final int? usageLimit;
  final bool usageUnlimited;
  final List<WebsiteEntry> websites;
  final List<ActivityEntry> activity;

  factory DashboardData.fromJson(Map<String, dynamic> json) {
    final Map<String, dynamic> user = _mapValue(
      json,
      'user',
      fallbacks: <String>['profile', 'account'],
    );
    Map<String, dynamic> merged = <String, dynamic>{...json, ...user};
    final Map<String, dynamic> usage = _mapValue(
      json,
      'usage',
      fallbacks: <String>['websites_usage', 'limits'],
    );
    merged = <String, dynamic>{...merged, ...usage};
    return DashboardData(
      name: _stringValue(merged, 'name', fallbacks: <String>['display_name', 'full_name']),
      email: _stringValue(merged, 'email'),
      role: _stringValue(merged, 'role'),
      colorHex: _stringValue(merged, 'color', fallbacks: <String>['avatar_color', 'profile_color']),
      usageUsed: _intValueOrNull(merged, 'used', fallbacks: <String>['website_count', 'websites_used', 'count']),
      usageLimit: _intValueOrNull(merged, 'limit', fallbacks: <String>['website_limit', 'max_websites']),
      usageUnlimited: _boolValue(merged, 'unlimited', fallbacks: <String>['is_unlimited']),
      websites: _listValue(json, 'websites', fallbacks: <String>['sites'])
          .map(WebsiteEntry.fromJson)
          .toList(growable: false),
      activity: _listValue(json, 'activity', fallbacks: <String>['history', 'events'])
          .map(ActivityEntry.fromJson)
          .toList(growable: false),
    );
  }
}

class DashboardApi {
  DashboardApi({required this.tokenStore, http.Client? httpClient})
      : _httpClient = httpClient ?? http.Client();

  final TokenStore tokenStore;
  final http.Client _httpClient;

  Future<DashboardData> fetchDashboard() async {
    final http.Response response = await _send(
      () => _httpClient.get(_uri('/api/dashboard'), headers: _authHeaders()),
      action: 'load your dashboard',
    );
    _throwForStatus(response, action: 'load your dashboard');
    return DashboardData.fromJson(_decodeObject(response.body));
  }

  // The avatar endpoint returns image bytes, not JSON. A 404 simply
  // means the user has no photo and the initials disc takes over.
  Future<Uint8List?> fetchAvatar() async {
    final String token = tokenStore.token ?? '';
    if (token.isEmpty) {
      return null;
    }
    try {
      final http.Response response = await _httpClient.get(
        _uri('/api/me/avatar'),
        headers: <String, String>{'Authorization': 'Bearer $token'},
      );
      if (response.statusCode == 200 && response.bodyBytes.isNotEmpty) {
        return response.bodyBytes;
      }
      return null;
    } catch (_) {
      return null;
    }
  }

  // POST /api/me/avatar takes one image in the multipart field
  // "avatar" (PNG or JPEG, capped at 512 KiB server side; the
  // server validates by bytes, not by the claimed type).
  Future<void> uploadAvatar(List<int> bytes, String filename) async {
    final http.MultipartRequest request =
        http.MultipartRequest('POST', _uri('/api/me/avatar'));
    request.headers.addAll(_authHeaders());
    request.files.add(
      http.MultipartFile.fromBytes('avatar', bytes, filename: filename),
    );
    final http.StreamedResponse streamed;
    try {
      streamed = await _httpClient.send(request);
    } on http.ClientException {
      throw const ApiException(
        'Could not reach the server to save your photo.',
      );
    }
    final http.Response response = await http.Response.fromStream(streamed);
    _throwForStatus(response, action: 'save your photo');
  }

  Future<void> updateProfile({String? name, String? colorHex}) async {
    final Map<String, String> body = <String, String>{
      if (name != null) 'name': name,
      if (colorHex != null) 'color': colorHex,
    };
    final http.Response response = await _send(
      () => _httpClient.patch(
        _uri('/api/me'),
        headers: _authHeaders(contentType: true),
        body: jsonEncode(body),
      ),
      action: 'save your profile',
    );
    _throwForStatus(response, action: 'save your profile');
  }

  Future<bool> fetchSecretStatus(String path) async {
    final http.Response response = await _send(
      () => _httpClient.get(_uri(path), headers: _authHeaders()),
      action: 'check a saved key',
    );
    _throwForStatus(response, action: 'check a saved key');
    final Map<String, dynamic> decoded = _decodeObject(response.body);
    for (final String key in <String>['set', 'configured', 'has_key', 'enabled', 'present']) {
      final Object? value = decoded[key];
      if (value is bool) {
        return value;
      }
    }
    return false;
  }

  Future<void> setMimoKey(String key) async {
    final http.Response response = await _send(
      () => _httpClient.put(
        _uri('/api/settings/mimo'),
        headers: _authHeaders(contentType: true),
        body: jsonEncode(<String, String>{'api_key': key}),
      ),
      action: 'save the panel key',
    );
    _throwForStatus(response, action: 'save the panel key');
  }

  Future<Map<String, dynamic>> fetchMailStatus() async {
    final http.Response response = await _send(
      () => _httpClient.get(_uri('/api/settings/mail'), headers: _authHeaders()),
      action: 'check the mail status',
    );
    _throwForStatus(response, action: 'check the mail status');
    return _decodeObject(response.body);
  }

  // The mail test endpoint reports the TRUE outcome in its body
  // either way (200 sent, 503 not configured, 502 send failed),
  // so this returns the decoded body for non-401 statuses instead
  // of throwing: the settings card shows what actually happened.
  Future<Map<String, dynamic>> sendMailTest() async {
    final http.Response response = await _send(
      () => _httpClient.post(
        _uri('/api/settings/mail/test'),
        headers: _authHeaders(),
      ),
      action: 'send a test email',
    );
    if (response.statusCode == 401) {
      tokenStore.expireSession();
      throw const ApiException(
        'Your session is invalid or expired. Log in again.',
        statusCode: 401,
      );
    }
    return _decodeObject(response.body);
  }

  Future<void> setGithubToken(String token) async {
    final http.Response response = await _send(
      () => _httpClient.put(
        _uri('/api/me/github'),
        headers: _authHeaders(contentType: true),
        body: jsonEncode(<String, String>{'token': token}),
      ),
      action: 'save your GitHub token',
    );
    _throwForStatus(response, action: 'save your GitHub token');
  }

  Future<ProviderSettings> fetchProviderSettings() async {
    final http.Response response = await _send(
      () => _httpClient.get(_uri('/api/me/provider'), headers: _authHeaders()),
      action: 'load your model provider settings',
    );
    _throwForStatus(response, action: 'load your model provider settings');
    return ProviderSettings.fromJson(_decodeObject(response.body));
  }

  // A 400 from this endpoint carries the refusal as plain text and
  // _throwForStatus passes it through as the exception message, so
  // the popup shows the server's own reason word for word.
  Future<ProviderSettings> saveProviderSettings(
    ProviderSettingsUpdate update,
  ) async {
    final http.Response response = await _send(
      () => _httpClient.put(
        _uri('/api/me/provider'),
        headers: _authHeaders(contentType: true),
        body: jsonEncode(update.toJson()),
      ),
      action: 'save your model provider settings',
    );
    _throwForStatus(response, action: 'save your model provider settings');
    return ProviderSettings.fromJson(_decodeObject(response.body));
  }

  // The judge route switch (admin only): which route every
  // server-default run on this workbench judges through. The
  // response carries key-set states only, never a key value.
  Future<JudgeRouteSettings> fetchJudgeRoute() async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri('/api/admin/judge-route'),
        headers: _authHeaders(),
      ),
      action: 'load the judge route switch',
    );
    _throwForStatus(response, action: 'load the judge route switch');
    return JudgeRouteSettings.fromJson(_decodeObject(response.body));
  }

  Future<JudgeRouteSettings> saveJudgeRoute(String route) async {
    final http.Response response = await _send(
      () => _httpClient.put(
        _uri('/api/admin/judge-route'),
        headers: _authHeaders(contentType: true),
        body: jsonEncode(<String, String>{'route': route}),
      ),
      action: 'move the judge route switch',
    );
    _throwForStatus(response, action: 'move the judge route switch');
    return JudgeRouteSettings.fromJson(_decodeObject(response.body));
  }

  // Extra results email recipients (admin only): the stored
  // list of addresses that receive a copy of every run
  // results email, on top of the run owner's own email.
  Future<ResultEmailRecipients> fetchResultEmailRecipients() async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri('/api/admin/result-email-recipients'),
        headers: _authHeaders(),
      ),
      action: 'load the results email copies list',
    );
    _throwForStatus(response, action: 'load the results email copies list');
    return ResultEmailRecipients.fromJson(_decodeObject(response.body));
  }

  Future<ResultEmailRecipients> saveResultEmailRecipients(
    List<String> recipients,
  ) async {
    final http.Response response = await _send(
      () => _httpClient.put(
        _uri('/api/admin/result-email-recipients'),
        headers: _authHeaders(contentType: true),
        body: jsonEncode(<String, List<String>>{'recipients': recipients}),
      ),
      action: 'save the results email copies list',
    );
    _throwForStatus(response, action: 'save the results email copies list');
    return ResultEmailRecipients.fromJson(_decodeObject(response.body));
  }

  // The rule engine's rules (admin only): every seed and
  // learned rule with its counters and verification proof.
  Future<List<EngineRuleEntry>> fetchEngineRules() async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri('/api/admin/engine/rules'),
        headers: _authHeaders(),
      ),
      action: 'load the engine rules',
    );
    _throwForStatus(response, action: 'load the engine rules');
    return parseEngineRules(_decodeObject(response.body));
  }

  // Moves one engine rule to a new status (active,
  // quarantined, or disabled). The server returns the
  // updated rule view.
  Future<EngineRuleEntry> setEngineRuleStatus(
    String id,
    String status,
  ) async {
    final http.Response response = await _send(
      () => _httpClient.patch(
        _uri('/api/admin/engine/rules/$id'),
        headers: _authHeaders(contentType: true),
        body: jsonEncode(<String, String>{'status': status}),
      ),
      action: 'change the engine rule status',
    );
    _throwForStatus(response, action: 'change the engine rule status');
    return EngineRuleEntry.fromJson(_decodeObject(response.body));
  }

  // Deletes one engine rule. The server reports the real
  // shape of the delete: removed outright for a learned
  // rule, tombstoned for a seed rule. The decoded response
  // is returned so the screen can say which one happened.
  Future<Map<String, dynamic>> deleteEngineRule(String id) async {
    final http.Response response = await _send(
      () => _httpClient.delete(
        _uri('/api/admin/engine/rules/$id'),
        headers: _authHeaders(),
      ),
      action: 'delete the engine rule',
    );
    _throwForStatus(response, action: 'delete the engine rule');
    return _decodeObject(response.body);
  }

  // The engine ROI report (admin only): per-run rows and
  // whole-history totals for the engine's zero-token
  // catches, the estimated tokens saved, and the measured
  // precheck versus panel time.
  Future<EngineROIReport> fetchEngineROI() async {
    final http.Response response = await _send(
      () => _httpClient.get(
        _uri('/api/admin/engine/roi'),
        headers: _authHeaders(),
      ),
      action: 'load the engine ROI report',
    );
    _throwForStatus(response, action: 'load the engine ROI report');
    return EngineROIReport.fromJson(_decodeObject(response.body));
  }

  Map<String, String> _authHeaders({bool contentType = false}) {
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
    if (response.statusCode == 400 || response.statusCode == 409) {
      final String detail = response.body
          .replaceAll(RegExp(r'<[^>]*>'), ' ')
          .trim();
      throw ApiException(
        detail.isEmpty || detail.length > 180
            ? 'The server rejected the request to $action.'
            : detail,
        statusCode: response.statusCode,
      );
    }
    throw ApiException(
      'The server returned ${response.statusCode} while trying to $action.',
      statusCode: response.statusCode,
    );
  }
}
