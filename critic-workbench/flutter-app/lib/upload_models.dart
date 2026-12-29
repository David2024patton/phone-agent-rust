// Wire records for the gated upload pipeline. Field names follow the
// /api/uploads contract exactly: snake_case only, the shape the
// server has emitted since release 1.34.0 (the one-release
// PascalCase fallback reads were removed as shim S1 of Lane 8).
enum UploadStatus { staged, gateRunning, blocked, promoted, unknown }

class StagedUpload {
  const StagedUpload({
    required this.id,
    required this.filename,
    required this.status,
    required this.rawStatus,
    required this.errors,
    required this.findingCounts,
    required this.ingestDateEt,
    required this.trust,
  });

  final String id;
  final String filename;
  final UploadStatus status;

  // The status string exactly as the server sent it. Unknown values are
  // shown to the user as-is instead of being dressed up as a known state.
  final String rawStatus;
  final List<String> errors;
  final Map<String, int> findingCounts;

  // Server-stamped ingest date (America/New_York), displayed verbatim.
  // The client never invents a date for an upload.
  final String ingestDateEt;
  final String trust;

  factory StagedUpload.fromJson(Map<String, dynamic> json) {
    final String rawStatus =
        _stringValue(json, 'status');
    return StagedUpload(
      id: _stringValue(json, 'id'),
      filename: _stringValue(json, 'filename'),
      status: _statusFromWire(rawStatus),
      rawStatus: rawStatus,
      errors: _stringList(json['errors']),
      findingCounts:
          _intMap(json['finding_counts']),
      ingestDateEt:
          _stringValue(json, 'ingest_date_et'),
      trust: _stringValue(json, 'trust'),
    );
  }

  String get statusLabel {
    switch (status) {
      case UploadStatus.staged:
        return 'Staged';
      case UploadStatus.gateRunning:
        return 'Gate running';
      case UploadStatus.blocked:
        return 'Blocked';
      case UploadStatus.promoted:
        return 'In Cortex';
      case UploadStatus.unknown:
        return rawStatus.isEmpty ? 'Unknown state' : rawStatus.replaceAll('_', ' ');
    }
  }

  // Trust values are server vocabulary (PLAN S11): unverified material is
  // never presented as fact, so unknown values display as sent and an
  // empty value falls back to the honest default.
  String get trustLabel {
    switch (trust) {
      case 'unverified':
        return 'Unverified';
      case 'ai_generated_unverified':
        return 'AI generated, unverified';
      case 'verified_source':
        return 'Verified source';
      case 'proven_working':
        return 'Proven working';
      case '':
        return 'Unverified';
      default:
        return trust.replaceAll('_', ' ');
    }
  }

  int get findingsTotal {
    return findingCounts.values.fold<int>(0, (int sum, int n) => sum + n);
  }
}

UploadStatus _statusFromWire(String value) {
  switch (value) {
    case 'staged':
      return UploadStatus.staged;
    case 'gate_running':
      return UploadStatus.gateRunning;
    case 'blocked':
      return UploadStatus.blocked;
    case 'promoted':
      return UploadStatus.promoted;
    default:
      return UploadStatus.unknown;
  }
}

String _stringValue(
  Map<String, dynamic> json,
  String key) {
  final Object? value =
      json[key];
  return value is String ? value : '';
}

List<String> _stringList(Object? value) {
  if (value is List<dynamic>) {
    return value
        .whereType<String>()
        .where((String entry) => entry.isNotEmpty)
        .toList(growable: false);
  }
  return const <String>[];
}

Map<String, int> _intMap(Object? value) {
  if (value is Map<dynamic, dynamic>) {
    final Map<String, int> parsed = <String, int>{};
    value.forEach((dynamic key, dynamic count) {
      if (key is String && count is num) {
        parsed[key] = count.toInt();
      }
    });
    return parsed;
  }
  return const <String, int>{};
}
