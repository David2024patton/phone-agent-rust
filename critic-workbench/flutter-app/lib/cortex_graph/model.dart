// Cortex graph model: part of the cortex graph library
// (modularity lane, Lane 8, Critic 8, record 65).
part of '../cortex_graph.dart';

// Canonical node-kind palette: a node's color says WHAT IT
// REPRESENTS, never who owns it. This table is law, with these exact
// values, and it is identical in every view of the brain: this map,
// the Cortex explorer, and the Cortex landing page. Change it
// everywhere or nowhere. A person's identity still comes from their
// photo or initials and their name; the color only says "person".
const Map<String, Color> kNodeKindColors = <String, Color>{
  'person': Color(0xFF39FF14),
  'business': Color(0xFFFF7518),
  'agent': Color(0xFF5271FF),
  'file': Color(0xFFFF7070),
  'docpage': Color(0xFF29D3EE),
  'symbol': Color(0xFF7BE495),
  'repo': Color(0xFFB18CFF),
  'api': Color(0xFFFF5DA2),
  'recipe': Color(0xFFFFD23F),
  'model': Color(0xFFE599F7),
  'concept': Color(0xFFF3EFFF),
  'other': Color(0xFFAB9BDC),
};

// The canonical color for one kind key; unknown keys wear the
// unknown/other color so nothing is ever dressed up as a kind it
// is not.
Color nodeKindColor(String kind) =>
    kNodeKindColors[kind] ?? kNodeKindColors['other']!;

// The canonical kind for a Cortex node type string, the set the
// promote door carries (Recipe, DocPage, Repo, File, Symbol, API,
// Model, Concept) plus Agent. Null for anything else, including
// the map's own structural types (person, source, chunk).
String? _kindForNodeType(String type) {
  switch (type.toLowerCase()) {
    case 'agent':
      return 'agent';
    case 'recipe':
      return 'recipe';
    case 'docpage':
      return 'docpage';
    case 'repo':
      return 'repo';
    case 'file':
      return 'file';
    case 'symbol':
      return 'symbol';
    case 'api':
      return 'api';
    case 'model':
      return 'model';
    case 'concept':
      return 'concept';
  }
  return null;
}

// File extensions that make a source a document (the File kind,
// shown as "PDF / document" in the legend) and extensions that make
// it code (the Symbol kind, shown as "Code").
const Set<String> _documentExtensions = <String>{
  'pdf', 'doc', 'docx', 'xls', 'xlsx', 'ppt', 'pptx', 'csv', 'tsv',
  'txt', 'md', 'rtf', 'odt', 'ods', 'odp',
};
const Set<String> _codeExtensions = <String>{
  'go', 'rs', 'py', 'js', 'ts', 'tsx', 'jsx', 'dart', 'java', 'c',
  'h', 'cpp', 'hpp', 'cs', 'rb', 'php', 'swift', 'kt', 'kts',
  'mojo', 'sh', 'json', 'yaml', 'yml', 'toml',
};

String _extensionOf(String segment) {
  final int dot = segment.lastIndexOf('.');
  if (dot < 0 || dot == segment.length - 1) {
    return '';
  }
  return segment.substring(dot + 1).toLowerCase();
}

// The kind a source node represents, read from the text that names
// it. The graph names a source with its origin: the URL for a web
// run, the repo URL for a repo run, the file name for an upload. A
// bare site root is the member's registered business site (the
// Business kind); one page under it is a web page (DocPage). A URL
// or path ending in a document or code file wears that file's kind.
String _kindForSource(CortexGraphNode node) {
  final String raw =
      node.label.trim().isNotEmpty ? node.label.trim() : node.id;
  final String text = raw.toLowerCase();
  final bool isUrl = text.startsWith('http://') ||
      text.startsWith('https://') ||
      text.contains('://');
  String host = '';
  String path = text;
  if (isUrl) {
    final Uri? uri = Uri.tryParse(raw);
    if (uri != null && uri.host.isNotEmpty) {
      host = uri.host.toLowerCase();
      path = uri.path.toLowerCase();
    }
  } else {
    // A bare domain, with or without a page path under it.
    final Match? domain = RegExp(
      r'^[a-z0-9-]+(\.[a-z0-9-]+)+(/.*)?$',
    ).firstMatch(text);
    if (domain != null && !_documentExtensions.contains(
          _extensionOf(text.split('/').first),
        ) &&
        !_codeExtensions.contains(_extensionOf(text.split('/').first))) {
      host = text.split('/').first;
      path = text.substring(host.length);
    }
  }
  if (host.isNotEmpty) {
    String lastSegment = '';
    for (final String segment in path.split('/')) {
      if (segment.isNotEmpty) {
        lastSegment = segment;
      }
    }
    final String ext = _extensionOf(lastSegment);
    if (_documentExtensions.contains(ext)) {
      return 'file';
    }
    if (_codeExtensions.contains(ext)) {
      return 'symbol';
    }
    if (host == 'github.com' ||
        host == 'gitlab.com' ||
        host == 'bitbucket.org' ||
        path.endsWith('.git')) {
      return 'repo';
    }
    if (path.isEmpty || path == '/') {
      return 'business';
    }
    return 'docpage';
  }
  final String lastSegment = text.split('/').last;
  final String ext = _extensionOf(lastSegment);
  if (_documentExtensions.contains(ext)) {
    return 'file';
  }
  if (_codeExtensions.contains(ext)) {
    return 'symbol';
  }
  if (text.endsWith('.git')) {
    return 'repo';
  }
  return 'other';
}

// One contributor to the brain. The avatar is a photo when the person
// put one up (hasPhoto) and initials when they did not; [initials]
// comes from the payload and is derived from the name when absent.
class CortexPerson {
  const CortexPerson({
    required this.id,
    required this.name,
    required this.hasPhoto,
    required this.initials,
  });

  final String id;
  final String name;
  final bool hasPhoto;
  final String initials;

  factory CortexPerson.fromJson(Map<String, dynamic> json) {
    final String name = _stringValue(json, 'name');
    final Object? rawInitials = json['initials'];
    return CortexPerson(
      id: _stringValue(json, 'id'),
      name: name,
      hasPhoto: json['has_photo'] == true,
      initials: rawInitials is String && rawInitials.isNotEmpty
          ? rawInitials
          : _initialsOf(name),
    );
  }
}

// One node of the brain graph, graph v2 shape: type is person, source,
// or chunk, with an owner (a person id, or "shared") and, on sources,
// a count of the pieces under it. Any unrecognized type is drawn as a
// chunk so nothing silently vanishes. The legacy v1 type "owner" is
// normalized to "person" at parse time.
class CortexGraphNode {
  const CortexGraphNode({
    required this.id,
    required this.type,
    required this.label,
    required this.trust,
    required this.owner,
    required this.count,
  });

  final String id;
  final String type;
  final String label;
  final String trust;
  final String owner;
  final int count;

  bool get isPerson => type == 'person';
  bool get isSource => type == 'source';
  bool get isChunk => !isPerson && !isSource;

  bool get isVerified =>
      trust == 'verified_source' || trust == 'proven_working';

  bool get isAiGenerated => trust == 'ai_generated_unverified';

  factory CortexGraphNode.fromJson(Map<String, dynamic> json) {
    final String rawType = _stringValue(json, 'type');
    final Object? rawCount = json['count'];
    return CortexGraphNode(
      id: _stringValue(json, 'id'),
      type: rawType == 'owner' ? 'person' : rawType,
      label: _stringValue(json, 'label'),
      trust: _stringValue(json, 'trust'),
      owner: _stringValue(json, 'owner'),
      count: rawCount is int ? rawCount : 0,
    );
  }

  CortexGraphNode withOwner(String resolvedOwner) {
    return CortexGraphNode(
      id: id,
      type: type,
      label: label,
      trust: trust,
      owner: resolvedOwner,
      count: count,
    );
  }
}

class CortexGraphEdge {
  const CortexGraphEdge({
    required this.from,
    required this.to,
    required this.kind,
  });

  final String from;
  final String to;
  final String kind;

  bool get isRelated => kind == 'related';

  factory CortexGraphEdge.fromJson(Map<String, dynamic> json) {
    return CortexGraphEdge(
      from: _stringValue(json, 'from'),
      to: _stringValue(json, 'to'),
      kind: _stringValue(json, 'kind'),
    );
  }
}

class CortexGraphData {
  const CortexGraphData({
    required this.people,
    required this.nodes,
    required this.edges,
    required this.truncated,
  });

  final List<CortexPerson> people;
  final List<CortexGraphNode> nodes;
  final List<CortexGraphEdge> edges;
  final bool truncated;

  bool get hasSharedContent =>
      nodes.any((CortexGraphNode node) => node.owner == 'shared');

  factory CortexGraphData.fromJson(Map<String, dynamic> json) {
    final Object? rawPeople = json['people'];
    final Object? rawNodes = json['nodes'];
    final Object? rawEdges = json['edges'];
    final Object? truncated = json['truncated'];
    final List<CortexGraphEdge> edges = rawEdges is List<dynamic>
        ? rawEdges
            .whereType<Map<String, dynamic>>()
            .map(CortexGraphEdge.fromJson)
            .toList(growable: false)
        : const <CortexGraphEdge>[];
    List<CortexGraphNode> nodes = rawNodes is List<dynamic>
        ? rawNodes
            .whereType<Map<String, dynamic>>()
            .map(CortexGraphNode.fromJson)
            .toList(growable: false)
        : const <CortexGraphNode>[];
    final Map<String, CortexPerson> personById = <String, CortexPerson>{};
    if (rawPeople is List<dynamic>) {
      for (final Map<String, dynamic> entry
          in rawPeople.whereType<Map<String, dynamic>>()) {
        final CortexPerson person = CortexPerson.fromJson(entry);
        if (person.id.isNotEmpty) {
          personById[person.id] = person;
        }
      }
    }
    // Legacy payloads carry no people array: synthesize one person per
    // owner-type node so the old single-owner layout still draws, with
    // initials avatars in the canonical person color.
    if (personById.isEmpty) {
      for (final CortexGraphNode node in nodes) {
        if (!node.isPerson) {
          continue;
        }
        final String name =
            node.label.isNotEmpty ? node.label : _nameFromId(node.id);
        personById[node.id] = CortexPerson(
          id: node.id,
          name: name,
          hasPhoto: false,
          initials: _initialsOf(name),
        );
      }
    }
    final List<CortexPerson> people = personById.values.toList(
      growable: false,
    );
    nodes = _resolveOwners(nodes, edges, personById);
    return CortexGraphData(
      people: people,
      nodes: nodes,
      edges: edges,
      truncated: truncated is bool ? truncated : false,
    );
  }

  // Fills in any missing node owner from the edges: a person node owns
  // itself, a source takes the person it hangs from (or "shared" when
  // it hangs from more than one), and a chunk takes its source's
  // owner. Nodes that already carry an owner keep it.
  static List<CortexGraphNode> _resolveOwners(
    List<CortexGraphNode> nodes,
    List<CortexGraphEdge> edges,
    Map<String, CortexPerson> personById,
  ) {
    final Map<String, CortexGraphNode> byId = <String, CortexGraphNode>{
      for (final CortexGraphNode node in nodes) node.id: node,
    };
    final Map<String, Set<String>> neighbors = <String, Set<String>>{};
    void link(String a, String b) {
      neighbors.putIfAbsent(a, () => <String>{}).add(b);
      neighbors.putIfAbsent(b, () => <String>{}).add(a);
    }

    for (final CortexGraphEdge edge in edges) {
      link(edge.from, edge.to);
    }
    final Map<String, String> resolved = <String, String>{};
    for (final CortexGraphNode node in nodes) {
      if (node.owner.isNotEmpty) {
        resolved[node.id] = node.owner;
      } else if (node.isPerson) {
        resolved[node.id] = node.id;
      }
    }
    String? personNeighbor(String id) {
      final Set<String> near = neighbors[id] ?? const <String>{};
      final List<String> people = near
          .where(
            (String other) =>
                personById.containsKey(other) ||
                (byId[other]?.isPerson ?? false),
          )
          .toList();
      if (people.length == 1) {
        return people.first;
      }
      if (people.length > 1) {
        return 'shared';
      }
      return null;
    }

    for (final CortexGraphNode node in nodes) {
      if (!node.isSource || resolved.containsKey(node.id)) {
        continue;
      }
      final String? owner = personNeighbor(node.id);
      if (owner != null) {
        resolved[node.id] = owner;
      }
    }
    final Map<String, String> chunkSources = <String, String>{};
    for (final CortexGraphEdge edge in edges) {
      final CortexGraphNode? a = byId[edge.from];
      final CortexGraphNode? b = byId[edge.to];
      if (a == null || b == null) {
        continue;
      }
      if (a.isSource && b.isChunk) {
        chunkSources[b.id] = a.id;
      } else if (b.isSource && a.isChunk) {
        chunkSources[a.id] = b.id;
      }
    }
    for (final CortexGraphNode node in nodes) {
      if (!node.isChunk || resolved.containsKey(node.id)) {
        continue;
      }
      final String? sourceId = chunkSources[node.id];
      final String? owner =
          sourceId == null ? null : resolved[sourceId];
      if (owner != null) {
        resolved[node.id] = owner;
      }
    }
    return nodes
        .map(
          (CortexGraphNode node) =>
              node.withOwner(resolved[node.id] ?? node.owner),
        )
        .toList(growable: false);
  }
}

class CortexGraphApi {
  CortexGraphApi(this.tokenStore, {http.Client? httpClient})
      : _httpClient = httpClient ?? http.Client();

  final TokenStore tokenStore;
  final http.Client _httpClient;

  static const String unreachableMessage =
      'Cortex is unreachable right now.';

  Future<CortexGraphData> fetchGraph(String query) async {
    final Uri uri = _uri('/api/cortex/graph').replace(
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
    _throwForStatus(response, action: 'load the graph');
    try {
      return CortexGraphData.fromJson(_decodeObject(response.body));
    } on FormatException {
      throw const ApiException(
        'The server returned an unreadable graph response.',
      );
    }
  }

  // A person's profile photo. Any failure at all (no photo, a missing
  // endpoint on an older server, a decode problem upstream) resolves
  // to null and the hub falls back to the initials disc; an avatar can
  // never break the map.
  Future<Uint8List?> fetchAvatarBytes(String personId) async {
    try {
      final Uri uri = _uri(
        '/api/people/${Uri.encodeComponent(personId)}/avatar',
      );
      final http.Response response = await _httpClient.get(
        uri,
        headers: _authHeaders(),
      );
      if (response.statusCode == 200 && response.bodyBytes.isNotEmpty) {
        return response.bodyBytes;
      }
      return null;
    } catch (_) {
      return null;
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
      // the session; the app hears it through the token store.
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
