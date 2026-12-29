// Cortex graph painter: part of the cortex graph library
// (modularity lane, Lane 8, Critic 8, record 65).
part of '../cortex_graph.dart';

// The painter. It reads the breathing clock from the repaint
// listenable, so a frame costs one canvas pass over the render lists
// and nothing else: no widget rebuilds, no layout, no new objects
// beyond the paths and shaders a frame inherently needs. Label
// painters are memoized per painter instance, and labels stay tiered
// by zoom for the same reason they were before: world-space type is
// illegibly small when zoomed out.
class _GraphPainter extends CustomPainter {
  _GraphPainter({
    required this.nodes,
    required this.edges,
    required this.avatarImages,
    required ValueNotifier<double> time,
    required this.showSourceLabels,
    required this.showChunkLabels,
  }) : _time = time,
       super(repaint: time);

  final List<_RenderNode> nodes;
  final List<_RenderEdge> edges;
  final Map<String, ui.Image> avatarImages;
  final ValueNotifier<double> _time;
  final bool showSourceLabels;
  final bool showChunkLabels;

  final Map<String, TextPainter> _labelCache = <String, TextPainter>{};

  @override
  void paint(Canvas canvas, Size size) {
    final double t = _time.value;
    final Rect stage = Offset.zero & size;
    canvas.drawRect(
      stage,
      Paint()
        ..shader = const LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomCenter,
          colors: <Color>[_Candy.stage, _Candy.stageDeep],
        ).createShader(stage),
    );
    canvas.drawCircle(
      _worldCenter,
      430,
      Paint()
        ..shader = RadialGradient(
          colors: <Color>[
            _Candy.stageGlow.withAlpha(110),
            _Candy.stageGlow.withAlpha(0),
          ],
        ).createShader(
          Rect.fromCircle(center: _worldCenter, radius: 430),
        ),
    );
    for (final _RenderEdge edge in edges) {
      if (!edge.related) {
        _paintEdge(canvas, edge, t);
      }
    }
    for (final _RenderEdge edge in edges) {
      if (edge.related) {
        _paintRelated(canvas, edge, t);
      }
    }
    for (final _RenderNode node in nodes) {
      _paintNode(canvas, node, t);
    }
    for (final _RenderNode node in nodes) {
      _paintLabel(canvas, node);
    }
  }

  void _paintEdge(Canvas canvas, _RenderEdge edge, double t) {
    final Path path = curvePath(edge.from, edge.to, t, edge.phase);
    final double dim = edge.dimmed ? 0.13 : 1.0;
    final double boost = edge.highlighted ? 1.4 : 1.0;
    canvas.drawPath(
      path,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 11 * boost
        ..strokeCap = StrokeCap.round
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 6)
        ..shader = ui.Gradient.linear(
          edge.from,
          edge.to,
          <Color>[
            edge.fromColor.withAlpha((80 * dim).round()),
            edge.toColor.withAlpha((80 * dim).round()),
          ],
          <double>[0, 1],
        ),
    );
    canvas.drawPath(
      path,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 5 * boost
        ..strokeCap = StrokeCap.round
        ..shader = ui.Gradient.linear(
          edge.from,
          edge.to,
          <Color>[
            edge.fromColor.withAlpha((135 * dim).round()),
            edge.toColor.withAlpha((135 * dim).round()),
          ],
          <double>[0, 1],
        ),
    );
    canvas.drawPath(
      path,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 1.4 * boost
        ..strokeCap = StrokeCap.round
        ..color = _Candy.filament.withAlpha((215 * dim).round()),
    );
  }

  void _paintRelated(Canvas canvas, _RenderEdge edge, double t) {
    final Path path = curvePath(edge.from, edge.to, t, edge.phase);
    final double dim = edge.dimmed ? 0.13 : 1.0;
    canvas.drawPath(
      path,
      Paint()
        ..style = PaintingStyle.stroke
        ..strokeWidth = 6
        ..strokeCap = StrokeCap.round
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 5)
        ..color = _Candy.yellow.withAlpha((45 * dim).round()),
    );
    final Paint dashPaint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2
      ..strokeCap = StrokeCap.round
      ..color = _Candy.yellow.withAlpha((240 * dim).round());
    for (final metric in path.computeMetrics()) {
      double distance = 0;
      bool draw = true;
      while (distance < metric.length) {
        final double segment = draw ? 13 : 10;
        if (draw) {
          canvas.drawPath(
            metric.extractPath(
              distance,
              math.min(distance + segment, metric.length),
            ),
            dashPaint,
          );
        }
        distance += segment;
        draw = !draw;
      }
    }
  }

  Paint _glossPaint(Offset center, double radius, Color base, double dim) {
    final int alpha = (255 * dim).round().clamp(0, 255);
    Color shade(double amount) => amount >= 0
        ? Color.lerp(base, const Color(0xFFFFFFFF), amount)!
        : Color.lerp(base, const Color(0xFF000000), -amount)!;
    final Paint paint = Paint()..style = PaintingStyle.fill;
    paint.shader = RadialGradient(
      center: const Alignment(-0.35, -0.4),
      radius: 1.0,
      colors: <Color>[
        shade(0.78).withAlpha(alpha),
        base.withAlpha(alpha),
        shade(-0.45).withAlpha(alpha),
      ],
      stops: const <double>[0.0, 0.52, 1.0],
    ).createShader(Rect.fromCircle(center: center, radius: radius));
    return paint;
  }

  void _paintNode(Canvas canvas, _RenderNode node, double t) {
    final double dim = node.dimmed ? 0.13 : 1.0;
    final Offset center = node.center;
    final double radius = node.radius;
    final Path glow = blobPath(center, radius * 1.32, node.spec, t);
    canvas.drawPath(
      glow,
      Paint()
        ..style = PaintingStyle.fill
        ..color = node.color.withAlpha(
          ((node.isPerson ? 38 : 46) * dim).round(),
        )
        ..maskFilter = const MaskFilter.blur(BlurStyle.normal, 9),
    );
    final Path body = blobPath(center, radius, node.spec, t);
    if (node.isPerson) {
      final ui.Image? photo = avatarImages[node.id];
      if (photo != null) {
        canvas.drawPath(
          body,
          Paint()
            ..style = PaintingStyle.fill
            ..color = const Color(0xFF140A2A).withAlpha(
              (255 * dim).round(),
            ),
        );
        canvas.save();
        canvas.clipPath(body);
        final Rect target = Rect.fromCircle(
          center: center,
          radius: radius * 0.92,
        );
        canvas.drawImageRect(
          photo,
          _coverSourceRect(photo, 1),
          target,
          Paint()..filterQuality = FilterQuality.medium,
        );
        if (dim < 1) {
          canvas.drawPath(
            body,
            Paint()
              ..style = PaintingStyle.fill
              ..color = _Candy.stageDeep.withAlpha(
                ((1 - dim) * 220).round(),
              ),
          );
        }
        canvas.restore();
        canvas.drawPath(
          body,
          Paint()
            ..style = PaintingStyle.stroke
            ..strokeWidth = 3
            ..color = node.color.withAlpha((255 * dim).round()),
        );
      } else {
        canvas.drawPath(body, _glossPaint(center, radius, node.color, dim));
        canvas.drawPath(
          body,
          Paint()
            ..style = PaintingStyle.stroke
            ..strokeWidth = 3
            ..color = node.color.withAlpha((255 * dim).round()),
        );
        _drawCenteredText(
          canvas,
          node.initials.isNotEmpty ? node.initials : _initialsOf(node.label),
          center,
          TextStyle(
            color: Colors.white.withAlpha((255 * dim).round()),
            fontSize: radius * 0.72,
            fontWeight: FontWeight.w800,
            fontFamily: 'Roboto',
          ),
          'initials|${node.id}',
        );
      }
    } else if (node.isSource) {
      canvas.drawPath(body, _glossPaint(center, radius, node.color, dim));
      canvas.drawPath(
        body,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2.2
          ..color = node.color.withAlpha((255 * dim).round()),
      );
    } else {
      // A chunk wears its kind color as its body (the kind of the
      // source it was cut from) and keeps its trust state as its
      // rim, so kind and trust stay two separate readings.
      canvas.drawPath(
        body,
        _glossPaint(center, radius, node.color, dim),
      );
      canvas.drawPath(
        body,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 2.4
          ..color = trustColor(node.trust).withAlpha((255 * dim).round()),
      );
    }
    // The glossy specular dot every candy sphere carries.
    final double specularAlpha = node.isPerson
        ? 82
        : node.isSource
        ? 100
        : 130;
    canvas.drawOval(
      Rect.fromCenter(
        center: center + Offset(-radius * 0.33, -radius * 0.4),
        width: radius * 0.62,
        height: radius * 0.4,
      ),
      Paint()
        ..style = PaintingStyle.fill
        ..color = Colors.white.withAlpha((specularAlpha * dim).round()),
    );
    if (node.selected) {
      canvas.drawPath(
        blobPath(center, radius * 1.2, node.spec, t),
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.8
          ..color = Colors.white.withAlpha(
            (230 * math.max(dim, 0.6)).round(),
          ),
      );
    }
    if (node.badge > 0) {
      final Offset badgeCenter =
          center + Offset(radius * 0.74, -radius * 0.74);
      canvas.drawCircle(
        badgeCenter,
        12,
        Paint()
          ..style = PaintingStyle.fill
          ..color = _Candy.yellow.withAlpha((255 * dim).round()),
      );
      canvas.drawCircle(
        badgeCenter,
        12,
        Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = 1.4
          ..color = _Candy.inkDark.withAlpha((255 * dim).round()),
      );
      _drawCenteredText(
        canvas,
        '+${node.badge}',
        badgeCenter,
        TextStyle(
          color: _Candy.inkDark.withAlpha((255 * dim).round()),
          fontSize: 11,
          fontWeight: FontWeight.w800,
          fontFamily: 'Roboto',
        ),
        'badge|${node.id}|${node.badge}',
      );
    }
  }

  Rect _coverSourceRect(ui.Image image, double targetAspect) {
    final double w = image.width.toDouble();
    final double h = image.height.toDouble();
    final double aspect = w / h;
    if (aspect > targetAspect) {
      final double cropWidth = h * targetAspect;
      return Rect.fromLTWH((w - cropWidth) / 2, 0, cropWidth, h);
    }
    final double cropHeight = w / targetAspect;
    return Rect.fromLTWH(0, (h - cropHeight) / 2, w, cropHeight);
  }

  TextPainter _textPainter(String key, String text, TextStyle style) {
    final TextPainter? cached = _labelCache[key];
    if (cached != null) {
      return cached;
    }
    final TextPainter painter = TextPainter(
      text: TextSpan(text: text, style: style),
      textDirection: TextDirection.ltr,
      maxLines: 1,
      ellipsis: '…',
    )..layout(maxWidth: 170);
    _labelCache[key] = painter;
    return painter;
  }

  void _drawCenteredText(
    Canvas canvas,
    String text,
    Offset center,
    TextStyle style,
    String key,
  ) {
    final TextPainter painter = _textPainter(key, text, style);
    painter.paint(
      canvas,
      Offset(
        center.dx - painter.width / 2,
        center.dy - painter.height / 2,
      ),
    );
  }

  void _paintLabel(Canvas canvas, _RenderNode node) {
    final bool selected = node.selected;
    if (node.isSource && !showSourceLabels && !selected) {
      return;
    }
    if (node.isChunk && !showChunkLabels && !selected) {
      return;
    }
    String label = node.label;
    if (label.length > 24) {
      label = '${label.substring(0, 23)}…';
    }
    if (label.isEmpty) {
      return;
    }
    final double fontSize = node.isPerson
        ? 16
        : node.isSource
        ? 12.5
        : 10.5;
    final FontWeight weight =
        node.isChunk ? FontWeight.w600 : FontWeight.w700;
    final double dim = node.dimmed ? 0.35 : 1.0;
    final TextPainter strokePainter = _textPainter(
      'ls|${node.id}|$label',
      label,
      TextStyle(
        fontSize: fontSize,
        fontWeight: weight,
        fontFamily: 'Roboto',
        foreground: Paint()
          ..style = PaintingStyle.stroke
          ..strokeWidth = node.isChunk ? 3 : 3.5
          ..color = _Candy.labelStroke.withAlpha((255 * dim).round()),
      ),
    );
    final TextPainter fillPainter = _textPainter(
      'lf|${node.id}|$label',
      label,
      TextStyle(
        color: (node.isChunk ? _Candy.textLav : Colors.white)
            .withAlpha((255 * dim).round()),
        fontSize: fontSize,
        fontWeight: weight,
        fontFamily: 'Roboto',
      ),
    );
    final Offset origin = Offset(
      node.center.dx - fillPainter.width / 2,
      node.center.dy + node.radius + 6,
    );
    strokePainter.paint(canvas, origin);
    fillPainter.paint(canvas, origin);
  }

  @override
  bool shouldRepaint(_GraphPainter oldDelegate) {
    return oldDelegate.nodes != nodes ||
        oldDelegate.edges != edges ||
        oldDelegate.avatarImages != avatarImages ||
        oldDelegate.showSourceLabels != showSourceLabels ||
        oldDelegate.showChunkLabels != showChunkLabels;
  }
}

// How a trust state is allowed to look, mirroring the search list and
// the concept legend: verified states get their own plain labels,
// everything else falls through to the same plain Not verified marker.
class _GraphTrust {
  const _GraphTrust({
    required this.label,
    required this.color,
    required this.backgroundColor,
    required this.icon,
  });

  final String label;
  final Color color;
  final Color backgroundColor;
  final IconData icon;

  factory _GraphTrust.forTrust(String trust) {
    switch (trust) {
      case 'proven_working':
        return _GraphTrust(
          label: 'Proven working',
          color: _Candy.trustProven,
          backgroundColor: _Candy.trustProven.withAlpha(30),
          icon: Icons.verified_outlined,
        );
      case 'verified_source':
        return _GraphTrust(
          label: 'Verified source',
          color: _Candy.trustVerified,
          backgroundColor: _Candy.trustVerified.withAlpha(30),
          icon: Icons.verified_outlined,
        );
      default:
        return _GraphTrust(
          label: 'Not verified',
          color: _Candy.trustUnverified,
          backgroundColor: _Candy.trustUnverified.withAlpha(30),
          icon: Icons.help_outline,
        );
    }
  }
}

// The map legend, in two readings that match how the painter
// paints: node kinds are body colors (the canonical palette, see
// kNodeKindColors), and trust states are the rim colors a chunk
// wears. Person identity is not listed: every person hub wears the
// person color, and who is who reads off the photo, initials, and
// name on the hub itself.
class _GraphLegend extends StatelessWidget {
  const _GraphLegend();

  @override
  Widget build(BuildContext context) {
    return Wrap(
      spacing: 16,
      runSpacing: 8,
      children: <Widget>[
        _LegendItem(fill: nodeKindColor('person'), label: 'Person'),
        _LegendItem(fill: nodeKindColor('business'), label: 'Business'),
        _LegendItem(fill: nodeKindColor('agent'), label: 'AI agent'),
        _LegendItem(
          fill: nodeKindColor('file'),
          label: 'PDF / document',
        ),
        _LegendItem(fill: nodeKindColor('docpage'), label: 'Web page'),
        _LegendItem(fill: nodeKindColor('symbol'), label: 'Code'),
        _LegendItem(fill: nodeKindColor('repo'), label: 'Repo'),
        _LegendItem(fill: nodeKindColor('api'), label: 'API'),
        _LegendItem(fill: nodeKindColor('recipe'), label: 'Recipe'),
        _LegendItem(fill: nodeKindColor('model'), label: 'Model'),
        _LegendItem(fill: nodeKindColor('concept'), label: 'Concept'),
        const _LegendItem(
          fill: _Candy.trustVerified,
          label: 'Verified source',
        ),
        const _LegendItem(fill: _Candy.trustProven, label: 'Proven working'),
        const _LegendItem(fill: _Candy.trustUnverified, label: 'Unverified'),
        const _LegendItem(
          fill: _Candy.trustAi,
          label: 'AI generated, unverified',
        ),
        const _RelatedLegendItem(),
      ],
    );
  }
}

class _LegendItem extends StatelessWidget {
  const _LegendItem({required this.fill, required this.label});

  final Color fill;
  final String label;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        Container(
          width: 12,
          height: 12,
          decoration: BoxDecoration(color: fill, shape: BoxShape.circle),
        ),
        const SizedBox(width: 7),
        Text(
          label,
          style: const TextStyle(color: _Candy.mutedLav, fontSize: 12.5),
        ),
      ],
    );
  }
}

class _RelatedLegendItem extends StatelessWidget {
  const _RelatedLegendItem();

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        SizedBox(
          width: 22,
          height: 10,
          child: CustomPaint(painter: _DashPainter()),
        ),
        const SizedBox(width: 7),
        const Text(
          'Related across people',
          style: TextStyle(color: _Candy.mutedLav, fontSize: 12.5),
        ),
      ],
    );
  }
}

class _DashPainter extends CustomPainter {
  @override
  void paint(Canvas canvas, Size size) {
    final Paint paint = Paint()
      ..style = PaintingStyle.stroke
      ..strokeWidth = 2
      ..color = _Candy.yellow;
    final double y = size.height / 2;
    double x = 0;
    while (x < size.width) {
      final double end = math.min(x + 6, size.width);
      canvas.drawLine(Offset(x, y), Offset(end, y), paint);
      x = end + 4;
    }
  }

  @override
  bool shouldRepaint(_DashPainter oldDelegate) => false;
}
