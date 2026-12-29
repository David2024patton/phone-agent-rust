// Cortex graph layout: part of the cortex graph library
// (modularity lane, Lane 8, Critic 8, record 65).
part of '../cortex_graph.dart';

// World geometry for the map. Positions are computed once per graph in
// a fixed 1000x1000 world and the viewer scales that world to fit.
const double _worldSize = 1000;
const Offset _worldCenter = Offset(500, 500);
const double _personRadius = 48;
const double _sourceRadius = 27;
const double _chunkRadius = 15;

class CortexGraphLayout {
  const CortexGraphLayout({
    required this.positions,
    required this.radii,
    required this.chunkSources,
    required this.personColors,
  });

  final Map<String, Offset> positions;
  final Map<String, double> radii;

  // Chunk id to the id of the source node it hangs from, from edges.
  final Map<String, String> chunkSources;

  // Display color per person id. Every person hub wears the
  // canonical person kind color (see kNodeKindColors): color says
  // what a node represents, and a hub represents a person.
  final Map<String, Color> personColors;
}

// Where the person hubs sit. A shared hub, when the payload carries
// one as a person, rides the top center; everyone else follows the
// settled arrangement: first person left, second right, further
// people along the bottom arc.
Offset _hubPosition(List<CortexPerson> people, int index) {
  final CortexPerson person = people[index];
  if (person.id == 'shared') {
    return const Offset(500, 195);
  }
  final List<CortexPerson> normals = people
      .where((CortexPerson p) => p.id != 'shared')
      .toList(growable: false);
  final int idx = normals.indexWhere(
    (CortexPerson p) => p.id == person.id,
  );
  final int n = normals.length;
  if (n <= 1) {
    return const Offset(500, 470);
  }
  if (n == 2) {
    return idx == 0 ? const Offset(290, 470) : const Offset(710, 470);
  }
  if (n == 3) {
    const List<Offset> spots = <Offset>[
      Offset(265, 415),
      Offset(735, 415),
      Offset(500, 735),
    ];
    return spots[idx];
  }
  if (n == 4) {
    const List<Offset> spots = <Offset>[
      Offset(265, 395),
      Offset(735, 395),
      Offset(320, 745),
      Offset(680, 745),
    ];
    return spots[idx];
  }
  if (idx == 0) {
    return const Offset(290, 470);
  }
  if (idx == 1) {
    return const Offset(710, 470);
  }
  final int rest = n - 2;
  final int j = idx - 2;
  final double angle =
      math.pi * (0.30 + 0.40 * (j + 0.5) / rest); // bottom arc
  return _worldCenter +
      Offset(300 * math.cos(angle), 300 * math.sin(angle));
}

Offset _clampToWorld(Offset point, double margin) {
  return Offset(
    point.dx.clamp(margin, _worldSize - margin),
    point.dy.clamp(margin, _worldSize - margin),
  );
}

// Deterministic layout: people keep payload order, sources and chunks
// are sorted by id, each person's sources fan on rings around their
// hub biased away from the world center, shared sources ride the
// center column, and chunks fan around their source away from the
// hub. Same input, same picture, every time.
CortexGraphLayout layoutCortexGraph(CortexGraphData data) {
  final Map<String, Offset> positions = <String, Offset>{};
  final Map<String, double> radii = <String, double>{};
  final Map<String, String> chunkSources = <String, String>{};
  final Map<String, Color> personColors = <String, Color>{};
  final Map<String, CortexGraphNode> byId = <String, CortexGraphNode>{
    for (final CortexGraphNode node in data.nodes) node.id: node,
  };
  int byIdOrder(CortexGraphNode a, CortexGraphNode b) =>
      a.id.compareTo(b.id);

  for (int i = 0; i < data.people.length; i++) {
    final CortexPerson person = data.people[i];
    personColors[person.id] = nodeKindColor('person');
    positions[person.id] = _hubPosition(data.people, i);
    radii[person.id] = _personRadius;
  }
  // Person-type nodes whose id is not a people id ride their owner's
  // hub so their edges still land somewhere honest.
  for (final CortexGraphNode node in data.nodes) {
    if (node.isPerson && !positions.containsKey(node.id)) {
      final Offset? hub = positions[node.owner];
      if (hub != null) {
        positions[node.id] = hub;
        radii[node.id] = _personRadius;
      }
    }
  }

  for (final CortexGraphEdge edge in data.edges) {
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

  final List<CortexGraphNode> sources = data.nodes
      .where((CortexGraphNode node) => node.isSource)
      .toList()
    ..sort(byIdOrder);
  final List<CortexGraphNode> chunks = data.nodes
      .where((CortexGraphNode node) => node.isChunk)
      .toList()
    ..sort(byIdOrder);

  // Sources fan around their person's hub.
  final Map<String, List<CortexGraphNode>> sourcesByOwner =
      <String, List<CortexGraphNode>>{};
  for (final CortexGraphNode source in sources) {
    if (source.owner == 'shared' || !positions.containsKey(source.owner)) {
      continue;
    }
    sourcesByOwner
        .putIfAbsent(source.owner, () => <CortexGraphNode>[])
        .add(source);
  }
  sourcesByOwner.forEach((String owner, List<CortexGraphNode> owned) {
    final Offset hub = positions[owner]!;
    final double baseAngle = hub == _worldCenter
        ? -math.pi / 2
        : math.atan2(hub.dy - _worldCenter.dy, hub.dx - _worldCenter.dx);
    int placed = 0;
    int ring = 0;
    while (placed < owned.length) {
      final int inRing = math.min(7, owned.length - placed);
      final double ringRadius = ring == 0 ? 208.0 : 208.0 + 108.0 * ring;
      final double spacing = 0.96;
      final double totalArc = math.min(
        2 * math.pi - 0.4,
        spacing * inRing,
      );
      final bool fullCircle = totalArc >= 2 * math.pi - 0.41;
      for (int k = 0; k < inRing; k++) {
        final CortexGraphNode source = owned[placed + k];
        final double angle = fullCircle
            ? baseAngle + 2 * math.pi * k / inRing
            : baseAngle - totalArc / 2 + totalArc * (k + 0.5) / inRing;
        positions[source.id] = _clampToWorld(
          hub +
              Offset(
                ringRadius * math.cos(angle),
                ringRadius * math.sin(angle),
              ),
          85,
        );
        radii[source.id] = _sourceRadius;
      }
      placed += inRing;
      ring++;
    }
  });

  // Shared sources ride the center column between the hubs.
  final List<CortexGraphNode> sharedSources = sources
      .where(
        (CortexGraphNode source) =>
            source.owner == 'shared' ||
            !positions.containsKey(source.owner) ||
            !sourcesByOwner.containsKey(source.owner),
      )
      .where(
        (CortexGraphNode source) => !positions.containsKey(source.id),
      )
      .toList(growable: false);
  for (int i = 0; i < sharedSources.length; i++) {
    final CortexGraphNode source = sharedSources[i];
    final double y = 500 + (i - (sharedSources.length - 1) / 2) * 118;
    positions[source.id] = _clampToWorld(Offset(500, y), 85);
    radii[source.id] = _sourceRadius;
  }
  for (final CortexGraphNode source in sources) {
    positions.putIfAbsent(source.id, () => _worldCenter);
    radii.putIfAbsent(source.id, () => _sourceRadius);
  }

  // Chunks fan around their source, away from the hub they belong to.
  final Map<String, List<CortexGraphNode>> chunksBySource =
      <String, List<CortexGraphNode>>{};
  final List<CortexGraphNode> orphanChunks = <CortexGraphNode>[];
  for (final CortexGraphNode chunk in chunks) {
    final String? sourceId = chunkSources[chunk.id];
    if (sourceId == null || !positions.containsKey(sourceId)) {
      orphanChunks.add(chunk);
    } else {
      chunksBySource
          .putIfAbsent(sourceId, () => <CortexGraphNode>[])
          .add(chunk);
    }
  }
  chunksBySource.forEach((String sourceId, List<CortexGraphNode> owned) {
    final Offset sourcePos = positions[sourceId]!;
    final CortexGraphNode? sourceNode = byId[sourceId];
    final Offset? hubPos =
        sourceNode == null ? null : positions[sourceNode.owner];
    final Offset outward = hubPos == null
        ? const Offset(0, 1)
        : (sourcePos - hubPos);
    final double baseAngle = outward.distance == 0
        ? math.pi / 2
        : math.atan2(outward.dy, outward.dx);
    final int n = owned.length;
    for (int j = 0; j < n; j++) {
      final double angle;
      final double radius;
      if (n <= 8) {
        final double arc = math.min(2 * math.pi, n * 0.85);
        angle = baseAngle - arc / 2 + arc * (j + 0.5) / n;
        radius = 104;
      } else {
        angle = baseAngle + 2 * math.pi * j / n;
        radius = j.isEven ? 104 : 160;
      }
      positions[owned[j].id] = _clampToWorld(
        sourcePos +
            Offset(radius * math.cos(angle), radius * math.sin(angle)),
        48,
      );
      radii[owned[j].id] = _chunkRadius;
    }
  });
  for (int j = 0; j < orphanChunks.length; j++) {
    final double angle = math.pi * (0.15 + 0.7 * (j + 0.5) / orphanChunks.length);
    positions[orphanChunks[j].id] = _clampToWorld(
      const Offset(500, 860) +
          Offset(150 * math.cos(angle), 60 * math.sin(angle)),
      48,
    );
    radii[orphanChunks[j].id] = _chunkRadius;
  }
  return CortexGraphLayout(
    positions: positions,
    radii: radii,
    chunkSources: chunkSources,
    personColors: personColors,
  );
}

// The breathing of one node: a rim phase and speed derived from the
// node id (deterministic, so a node always breathes the same way) and
// an amplitude by node kind. The rim radius is modulated by two sine
// waves traveling at different rates, so bulges push out from the
// center, migrate around the rim, and relax again.
class _BlobSpec {
  const _BlobSpec({
    required this.phase,
    required this.rate,
    required this.amp,
  });

  final double phase;
  final double rate;
  final double amp;

  factory _BlobSpec.forNode(String id, String kind) {
    final int seed = _hashString(id);
    final double amp;
    switch (kind) {
      case 'person':
        amp = 0.075;
      case 'source':
        amp = 0.095;
      default:
        amp = 0.12;
    }
    return _BlobSpec(
      phase: (seed % 628) / 100,
      rate: 2 * math.pi / (4.2 + (seed % 37) / 10),
      amp: amp,
    );
  }
}

// A closed liquid blob path through 10 rim points, joined by a
// Catmull-Rom spline so the surface stays smooth and organic. At any
// time t the rim is deformed; it is never a perfect circle.
Path blobPath(Offset center, double radius, _BlobSpec spec, double t) {
  const int n = 10;
  final List<Offset> points = List<Offset>.generate(n, (int i) {
    final double angle = i / n * 2 * math.pi;
    final double m = 0.62 *
            math.sin(t * spec.rate + spec.phase + i * 2.39) +
        0.38 *
            math.sin(t * spec.rate * 1.71 + spec.phase * 1.31 + i * 4.11);
    final double r = radius * (1 + spec.amp * m);
    return center + Offset(r * math.cos(angle), r * math.sin(angle));
  });
  final Path path = Path()
    ..moveTo(points[0].dx, points[0].dy);
  for (int i = 0; i < n; i++) {
    final Offset p0 = points[(i + n - 1) % n];
    final Offset p1 = points[i];
    final Offset p2 = points[(i + 1) % n];
    final Offset p3 = points[(i + 2) % n];
    path.cubicTo(
      p1.dx + (p2.dx - p0.dx) / 6,
      p1.dy + (p2.dy - p0.dy) / 6,
      p2.dx - (p3.dx - p1.dx) / 6,
      p2.dy - (p3.dy - p1.dy) / 6,
      p2.dx,
      p2.dy,
    );
  }
  path.close();
  return path;
}

// Every connection is a bent quadratic curve: the control point sits
// off the chord, perpendicular to it, and sways a few units with the
// breathing so the web feels alive. No straight segments, ever.
Path curvePath(Offset a, Offset b, double t, double phase) {
  final Offset mid = Offset((a.dx + b.dx) / 2, (a.dy + b.dy) / 2);
  final double dx = b.dx - a.dx;
  final double dy = b.dy - a.dy;
  final double d = math.max(1, math.sqrt(dx * dx + dy * dy));
  final double off =
      math.min(30, d * 0.16) + math.sin(t * 0.55 + phase) * 3.2;
  final Offset control = mid + Offset(-dy / d * off, dx / d * off);
  return Path()
    ..moveTo(a.dx, a.dy)
    ..quadraticBezierTo(control.dx, control.dy, b.dx, b.dy);
}

int _hashString(String value) {
  int hash = 0;
  for (final int unit in value.codeUnits) {
    hash = (hash * 31 + unit) & 0x7fffffff;
  }
  return hash;
}

String _stringValue(Map<String, dynamic> json, String key) {
  final Object? value = json[key];
  return value is String ? value : '';
}

String _nameFromId(String id) {
  final int split = id.lastIndexOf(':');
  final String tail = split >= 0 ? id.substring(split + 1) : id;
  if (tail.isEmpty) {
    return 'Owner';
  }
  return tail[0].toUpperCase() + tail.substring(1);
}

String _initialsOf(String name) {
  final List<String> words = name
      .trim()
      .split(RegExp(r'\s+'))
      .where((String word) => word.isNotEmpty)
      .toList(growable: false);
  if (words.isEmpty) {
    return '?';
  }
  if (words.length == 1) {
    return words.first[0].toUpperCase();
  }
  return (words.first[0] + words.last[0]).toUpperCase();
}

// The trust color a chunk wears as its rim, from the concept legend.
Color trustColor(String trust) {
  switch (trust) {
    case 'verified_source':
      return _Candy.trustVerified;
    case 'proven_working':
      return _Candy.trustProven;
    case 'ai_generated_unverified':
      return _Candy.trustAi;
    default:
      return _Candy.trustUnverified;
  }
}
