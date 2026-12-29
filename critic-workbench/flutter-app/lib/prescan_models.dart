import 'dart:convert';

// Browser pre-scan models (TODO T-I.15). The pre-scan runs the
// rule engine entirely in the browser over material that has
// not been submitted anywhere: these types carry the files to
// scan, build the EvalRequest JSON document in the engine's
// wire shape (the same shape the server's Bridge marshals),
// and carry the findings back out. This file is platform
// independent; the client that talks to the wasm host is the
// conditional export in prescan_api.dart.

/// One file to pre-scan: a name the snapshot will carry and
/// its full text content.
class PrescanFile {
  const PrescanFile({required this.path, required this.content});

  final String path;
  final String content;

  int get sizeBytes => utf8.encode(content).length;
}

/// One deterministic engine catch, mirroring the wire Finding.
class PrescanFinding {
  const PrescanFinding({
    required this.ruleId,
    required this.severity,
    required this.title,
    required this.message,
    required this.path,
    required this.line,
    required this.quote,
  });

  factory PrescanFinding.fromJson(Map<String, dynamic> json) {
    return PrescanFinding(
      ruleId: json['rule_id'] as String? ?? '',
      severity: json['severity'] as String? ?? '',
      title: json['title'] as String? ?? '',
      message: json['message'] as String? ?? '',
      path: json['path'] as String? ?? '',
      line: (json['line'] as num?)?.toInt() ?? 0,
      quote: json['quote'] as String? ?? '',
    );
  }

  final String ruleId;
  final String severity;
  final String title;
  final String message;
  final String path;
  final int line;
  final String quote;

  String get location => line > 0 ? '$path:$line' : path;
}

/// The outcome of one pre-scan: findings plus the engine's
/// own run statistics, so the screen can say how much was
/// actually judged.
class PrescanResult {
  const PrescanResult({
    required this.findings,
    required this.rulesEvaluated,
    required this.rulesRefused,
    required this.filesScanned,
    required this.refusalNotes,
  });

  factory PrescanResult.fromResultJson(String raw) {
    final Map<String, dynamic> doc =
        jsonDecode(raw) as Map<String, dynamic>;
    final String? error = doc['error'] as String?;
    if (error != null && error.isNotEmpty) {
      throw StateError('The rule engine refused the scan: $error');
    }
    final List<dynamic> rawFindings =
        doc['findings'] as List<dynamic>? ?? const <dynamic>[];
    final List<dynamic> rawRefusals =
        doc['refusals'] as List<dynamic>? ?? const <dynamic>[];
    final Map<String, dynamic> stats =
        doc['stats'] as Map<String, dynamic>? ?? const <String, dynamic>{};
    return PrescanResult(
      findings: <PrescanFinding>[
        for (final dynamic f in rawFindings)
          PrescanFinding.fromJson(f as Map<String, dynamic>),
      ],
      rulesEvaluated: (stats['rules_evaluated'] as num?)?.toInt() ?? 0,
      rulesRefused: (stats['rules_refused'] as num?)?.toInt() ?? 0,
      filesScanned: (stats['files_scanned'] as num?)?.toInt() ?? 0,
      refusalNotes: <String>[
        for (final dynamic r in rawRefusals)
          '${(r as Map<String, dynamic>)['rule_id']}: ${r['reason']}',
      ],
    );
  }

  final List<PrescanFinding> findings;
  final int rulesEvaluated;
  final int rulesRefused;
  final int filesScanned;
  final List<String> refusalNotes;
}

/// Builds the EvalRequest JSON document for one pre-scan, in
/// the exact wire shape internal/ruleengine marshals on the
/// server: schema_version, snapshot, rules, config. The rules
/// arrive already parsed (the seed pack from the module, or
/// the rules array of a pasted bundle) and pass through
/// untouched, so the browser evaluates the same rule bytes
/// the server would.
String buildPrescanRequestJson({
  required List<PrescanFile> files,
  required List<dynamic> rules,
}) {
  final Map<String, dynamic> request = <String, dynamic>{
    'schema_version': '1.0',
    'snapshot': <String, dynamic>{
      'schema_version': '1.0',
      'run_id': 'browser-prescan',
      'target_kind': 'text',
      'files': <Map<String, dynamic>>[
        for (final PrescanFile f in files)
          <String, dynamic>{
            'path': f.path,
            'language': languageForPath(f.path),
            'size_bytes': f.sizeBytes,
            'content': f.content,
          },
      ],
    },
    'rules': rules,
    'config': <String, dynamic>{
      'regex_size_limit_bytes': 65536,
      'max_matches_per_rule': 20,
    },
  };
  return jsonEncode(request);
}

/// Extracts the rules array from a downloaded bundle document
/// (the /api/admin/engine/bundle.json shape). Throws a
/// FormatException with a plain message when the text is not
/// a bundle, so the screen can show the reason.
List<dynamic> rulesFromBundleJson(String raw) {
  final dynamic doc = jsonDecode(raw);
  if (doc is! Map<String, dynamic>) {
    throw const FormatException('That text is not a rules bundle.');
  }
  final dynamic rules = doc['rules'];
  if (rules is! List<dynamic>) {
    throw const FormatException(
      'That bundle carries no rules list. Download it from the '
      'admin engine rules bundle door.',
    );
  }
  return rules;
}

/// Language tag for the snapshot's informational language
/// field, mirroring the server snapshot builder's extension
/// table for the extensions it names.
String languageForPath(String path) {
  final String lower = path.toLowerCase();
  final int dot = lower.lastIndexOf('.');
  if (dot < 0) {
    return '';
  }
  switch (lower.substring(dot)) {
    case '.go':
      return 'go';
    case '.js':
    case '.mjs':
      return 'javascript';
    case '.ts':
      return 'typescript';
    case '.tsx':
      return 'tsx';
    case '.jsx':
      return 'jsx';
    case '.html':
    case '.htm':
      return 'html';
    case '.css':
      return 'css';
    case '.json':
      return 'json';
    case '.md':
      return 'markdown';
    case '.rs':
      return 'rust';
    default:
      return '';
  }
}
