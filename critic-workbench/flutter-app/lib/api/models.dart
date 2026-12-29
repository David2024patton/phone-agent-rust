// API records stay separate from widgets so screens consume typed values
// instead of reaching into decoded JSON individually.
class UserProfile {
  const UserProfile({
    required this.id,
    required this.owner,
    required this.email,
    required this.role,
  });

  final String id;
  final String owner;
  final String email;
  final String role;

  factory UserProfile.fromJson(Map<String, dynamic> json) {
    return UserProfile(
      id: _stringValue(json, 'id'),
      owner: _stringValue(json, 'owner'),
      email: _stringValue(json, 'email'),
      role: _stringValue(json, 'role'),
    );
  }

  Map<String, String> toStorage() {
    return <String, String>{
      'id': id,
      'owner': owner,
      'email': email,
      'role': role,
    };
  }
}

class AuthSession {
  const AuthSession({
    required this.token,
    required this.expiresAt,
    required this.user,
  });

  final String token;
  final DateTime? expiresAt;
  final UserProfile user;

  factory AuthSession.fromJson(Map<String, dynamic> json) {
    final Object? rawUser = json['user'];
    if (rawUser is! Map<String, dynamic>) {
      throw const FormatException('Login response did not include a user.');
    }
    final Object? rawExpiry = json['expires_at'];
    return AuthSession(
      token: _stringValue(json, 'token'),
      expiresAt: rawExpiry is String ? DateTime.tryParse(rawExpiry) : null,
      user: UserProfile.fromJson(rawUser),
    );
  }
}

class ApiKeyRecord {
  const ApiKeyRecord({
    required this.id,
    required this.userId,
    required this.name,
    required this.prefix,
    required this.createdAt,
    required this.lastUsedAt,
    required this.revoked,
  });

  final String id;
  final String userId;
  final String name;
  final String prefix;
  final DateTime? createdAt;
  final DateTime? lastUsedAt;
  final bool revoked;

  factory ApiKeyRecord.fromJson(Map<String, dynamic> json) {
    return ApiKeyRecord(
      id: _stringValue(json, 'ID', fallbackKey: 'id'),
      userId: _stringValue(json, 'UserID', fallbackKey: 'user_id'),
      name: _stringValue(json, 'Name', fallbackKey: 'name'),
      prefix: _stringValue(json, 'Prefix', fallbackKey: 'prefix'),
      createdAt: _dateValue(json, 'CreatedAt', fallbackKey: 'created_at'),
      lastUsedAt: _dateValue(json, 'LastUsedAt', fallbackKey: 'last_used_at'),
      revoked: _boolValue(json, 'Revoked', fallbackKey: 'revoked'),
    );
  }
}

class CreatedApiKey {
  const CreatedApiKey({
    required this.record,
    required this.plaintext,
    required this.note,
  });

  final ApiKeyRecord record;
  final String plaintext;
  final String note;

  factory CreatedApiKey.fromJson(Map<String, dynamic> json) {
    final Object? rawKey = json['key'];
    if (rawKey is! Map<String, dynamic>) {
      throw const FormatException('Key response did not include a key.');
    }
    return CreatedApiKey(
      record: ApiKeyRecord.fromJson(rawKey),
      plaintext: _stringValue(json, 'plaintext'),
      note: _stringValue(json, 'note'),
    );
  }
}

String _stringValue(
  Map<String, dynamic> json,
  String key, {
  String? fallbackKey,
}) {
  final Object? value = json[key] ?? (fallbackKey == null ? null : json[fallbackKey]);
  return value is String ? value : '';
}

DateTime? _dateValue(
  Map<String, dynamic> json,
  String key, {
  String? fallbackKey,
}) {
  final Object? value = json[key] ?? (fallbackKey == null ? null : json[fallbackKey]);
  return value is String ? DateTime.tryParse(value) : null;
}

bool _boolValue(
  Map<String, dynamic> json,
  String key, {
  String? fallbackKey,
}) {
  final Object? value = json[key] ?? (fallbackKey == null ? null : json[fallbackKey]);
  return value is bool ? value : false;
}
