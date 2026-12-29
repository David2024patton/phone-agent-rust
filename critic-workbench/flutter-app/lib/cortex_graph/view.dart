// Cortex graph view: part of the cortex graph library
// (modularity lane, Lane 8, Critic 8, record 65).
part of '../cortex_graph.dart';

// What one frame needs to draw one node. Built once per widget build
// from the layout and the interaction state; the painter animates
// these without any widget rebuilds.
class _RenderNode {
  const _RenderNode({
    required this.id,
    required this.kind,
    required this.center,
    required this.radius,
    required this.color,
    required this.label,
    required this.spec,
    this.trust = '',
    this.initials = '',
    this.badge = 0,
    this.dimmed = false,
    this.selected = false,
  });

  final String id;
  final String kind; // person, source, or chunk
  final Offset center;
  final double radius;
  final Color color;
  final String label;
  final _BlobSpec spec;
  final String trust;
  final String initials;
  final int badge;
  final bool dimmed;
  final bool selected;

  bool get isPerson => kind == 'person';
  bool get isSource => kind == 'source';
  bool get isChunk => kind == 'chunk';
}

class _RenderEdge {
  const _RenderEdge({
    required this.from,
    required this.to,
    required this.fromColor,
    required this.toColor,
    required this.phase,
    this.related = false,
    this.dimmed = false,
    this.highlighted = false,
  });

  final Offset from;
  final Offset to;
  final Color fromColor;
  final Color toColor;
  final double phase;
  final bool related;
  final bool dimmed;
  final bool highlighted;
}

class _Selection {
  const _Selection(this.kind, this.id);

  final String kind; // person, source, or chunk
  final String id;
}

// The map itself. It fetches the graph for [query] on mount and again
// whenever the query changes, and renders loading, failure, empty, and
// graph states in the same card shapes the Cortex tab already uses.
class CortexGraphView extends StatefulWidget {
  const CortexGraphView({super.key, required this.query});

  final String query;

  @override
  State<CortexGraphView> createState() => _CortexGraphViewState();
}

class _CortexGraphViewState extends State<CortexGraphView> {
  late final CortexGraphApi _api = CortexGraphApi(TokenStore());
  final TransformationController _transform = TransformationController()
    ..value = (Matrix4.identity()..scale(0.35, 0.35));

  // The breathing clock. A plain timer at 33ms (30fps-equivalent)
  // feeds elapsed seconds into a notifier the painter listens to, so
  // animation repaints the canvas only and never rebuilds a widget.
  // The timer dies with the view (switching to Search disposes it),
  // and reduced-motion systems never start it.
  final ValueNotifier<double> _time = ValueNotifier<double>(0);
  Timer? _ticker;
  DateTime? _tickerStart;
  late final bool _reduceMotion = WidgetsBinding
      .instance.platformDispatcher.accessibilityFeatures.disableAnimations;

  CortexGraphData? _data;
  CortexGraphLayout? _layout;
  bool _loading = true;
  // The last graph load failed; the failure itself pops up in a
  // box, and this flag drives the standing retry card.
  bool _loadFailed = false;
  bool _unreachable = false;
  bool _needsFit = false;

  final Set<String> _expandedSources = <String>{};
  final Set<String> _foldedPeople = <String>{};
  final Set<String> _avatarRequested = <String>{};
  Map<String, ui.Image> _avatarImages = <String, ui.Image>{};
  String _filter = 'all';
  _Selection? _selection;
  List<_RenderNode> _hitNodes = const <_RenderNode>[];

  @override
  void initState() {
    super.initState();
    if (!_reduceMotion) {
      _tickerStart = DateTime.now();
      _ticker = Timer.periodic(const Duration(milliseconds: 33), (_) {
        final DateTime? start = _tickerStart;
        if (start != null) {
          _time.value =
              DateTime.now().difference(start).inMilliseconds / 1000.0;
        }
      });
    }
    _load();
  }

  @override
  void didUpdateWidget(CortexGraphView oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (oldWidget.query != widget.query) {
      _expandedSources.clear();
      _foldedPeople.clear();
      _selection = null;
      _filter = 'all';
      _load();
    }
  }

  @override
  void dispose() {
    _ticker?.cancel();
    _time.dispose();
    _transform.dispose();
    super.dispose();
  }

  Future<void> _load() async {
    if (widget.query.trim().isEmpty) {
      setState(() {
        _loading = false;
        _data = null;
        _layout = null;
        _loadFailed = false;
      });
      return;
    }
    setState(() {
      _loading = true;
      _loadFailed = false;
      _unreachable = false;
    });
    try {
      final CortexGraphData data = await _api.fetchGraph(widget.query);
      if (mounted) {
        final CortexGraphLayout layout = layoutCortexGraph(data);
        setState(() {
          _data = data;
          _layout = layout;
          _needsFit = true;
          // One source starts open so the drill-down shows at once:
          // the first person's first source that holds pieces.
          final CortexGraphNode? firstOpen = _firstExpandableSource(
            data,
            layout,
          );
          if (firstOpen != null) {
            _expandedSources.add(firstOpen.id);
            _selection = _Selection('source', firstOpen.id);
          }
        });
        _requestAvatars(data);
      }
    } on ApiException catch (error) {
      if (mounted) {
        setState(() {
          _data = null;
          _layout = null;
          _loadFailed = true;
          _unreachable = error.statusCode == 502;
        });
        showErrorPopup(context, error.message);
      }
    } catch (_) {
      if (mounted) {
        setState(() {
          _data = null;
          _layout = null;
          _loadFailed = true;
          _unreachable = false;
        });
        showErrorPopup(context, 'The graph could not be loaded. Try again.');
      }
    } finally {
      if (mounted) {
        setState(() => _loading = false);
      }
    }
  }

  CortexGraphNode? _firstExpandableSource(
    CortexGraphData data,
    CortexGraphLayout layout,
  ) {
    final Map<String, int> childCounts = <String, int>{};
    for (final String sourceId in layout.chunkSources.values) {
      childCounts[sourceId] = (childCounts[sourceId] ?? 0) + 1;
    }
    final List<CortexGraphNode> sources = data.nodes
        .where((CortexGraphNode node) => node.isSource)
        .toList()
      ..sort(
        (CortexGraphNode a, CortexGraphNode b) => a.id.compareTo(b.id),
      );
    for (final String personId in <String>[
      ...data.people.map((CortexPerson p) => p.id),
      'shared',
    ]) {
      for (final CortexGraphNode source in sources) {
        if (source.owner == personId &&
            (childCounts[source.id] ?? 0) > 0) {
          return source;
        }
      }
    }
    return null;
  }

  void _requestAvatars(CortexGraphData data) {
    for (final CortexPerson person in data.people) {
      if (!person.hasPhoto || _avatarRequested.contains(person.id)) {
        continue;
      }
      _avatarRequested.add(person.id);
      _api.fetchAvatarBytes(person.id).then((Uint8List? bytes) async {
        if (bytes == null || !mounted) {
          return;
        }
        final ui.Image? image = await _decodeImage(bytes);
        if (image == null || !mounted) {
          return;
        }
        setState(() {
          _avatarImages = Map<String, ui.Image>.of(_avatarImages)
            ..[person.id] = image;
        });
      });
    }
  }

  CortexGraphNode? _nodeById(String id) {
    final CortexGraphData? data = _data;
    if (data == null) {
      return null;
    }
    for (final CortexGraphNode node in data.nodes) {
      if (node.id == id) {
        return node;
      }
    }
    return null;
  }

  CortexPerson? _personById(String id) {
    final CortexGraphData? data = _data;
    if (data == null) {
      return null;
    }
    for (final CortexPerson person in data.people) {
      if (person.id == id) {
        return person;
      }
    }
    return null;
  }

  Color _colorForOwner(String owner, CortexGraphLayout layout) {
    if (owner == 'shared') {
      return _Candy.yellow;
    }
    return layout.personColors[owner] ?? _Candy.cyan;
  }

  // The canonical kind color for one graph node (see
  // kNodeKindColors). A node typed with a Cortex node type wears
  // that type's kind; a source wears the kind its origin names; a
  // chunk wears the kind of the source it was cut from, because a
  // piece of a PDF is PDF material and a piece of a page is page
  // material.
  Color _kindColorForNode(CortexGraphNode node, CortexGraphLayout layout) {
    if (node.isPerson) {
      return nodeKindColor('person');
    }
    final String? typed = _kindForNodeType(node.type);
    if (typed != null) {
      return nodeKindColor(typed);
    }
    if (node.isSource) {
      return nodeKindColor(_kindForSource(node));
    }
    final String? sourceId = layout.chunkSources[node.id];
    final CortexGraphNode? source =
        sourceId == null ? null : _nodeById(sourceId);
    if (source != null && source.isSource) {
      return nodeKindColor(_kindForSource(source));
    }
    return nodeKindColor('other');
  }

  Color _colorForNode(String id, CortexGraphLayout layout) {
    if (_personById(id) != null) {
      return nodeKindColor('person');
    }
    final CortexGraphNode? node = _nodeById(id);
    if (node == null) {
      return nodeKindColor('other');
    }
    return _kindColorForNode(node, layout);
  }

  bool _sourceVisible(CortexGraphNode source) {
    return !_foldedPeople.contains(source.owner);
  }

  bool _chunkVisible(CortexGraphNode chunk, CortexGraphLayout layout) {
    final String? sourceId = layout.chunkSources[chunk.id];
    if (sourceId == null || !_expandedSources.contains(sourceId)) {
      return false;
    }
    final CortexGraphNode? source = _nodeById(sourceId);
    return source != null && _sourceVisible(source);
  }

  bool _endpointVisible(String id, CortexGraphLayout layout) {
    if (_personById(id) != null) {
      return true;
    }
    final CortexGraphNode? node = _nodeById(id);
    if (node == null) {
      return layout.positions.containsKey(id);
    }
    if (node.isPerson) {
      return true;
    }
    if (node.isSource) {
      return _sourceVisible(node);
    }
    return _chunkVisible(node, layout);
  }

  bool _matchesFilter(String ownerKey) {
    if (_filter == 'all') {
      return true;
    }
    if (_filter == 'shared') {
      return ownerKey == 'shared';
    }
    // A person's filter keeps the shared work lit, like the concepts.
    return ownerKey == _filter || ownerKey == 'shared';
  }

  String _ownerKeyOf(_RenderNode node) {
    if (node.isPerson) {
      return node.id;
    }
    return _nodeById(node.id)?.owner ?? 'shared';
  }

  List<_RenderNode> _buildRenderNodes(
    CortexGraphData data,
    CortexGraphLayout layout,
  ) {
    final List<_RenderNode> sources = <_RenderNode>[];
    final List<_RenderNode> chunks = <_RenderNode>[];
    final List<_RenderNode> persons = <_RenderNode>[];
    final Map<String, int> childCounts = <String, int>{};
    for (final String sourceId in layout.chunkSources.values) {
      childCounts[sourceId] = (childCounts[sourceId] ?? 0) + 1;
    }
    for (final CortexGraphNode node in data.nodes) {
      final Offset? position = layout.positions[node.id];
      if (position == null) {
        continue;
      }
      if (node.isSource) {
        if (!_sourceVisible(node)) {
          continue;
        }
        final int total = math.max(
          childCounts[node.id] ?? 0,
          node.count,
        );
        final _RenderNode render = _RenderNode(
          id: node.id,
          kind: 'source',
          center: position,
          radius: layout.radii[node.id] ?? _sourceRadius,
          color: _kindColorForNode(node, layout),
          label: node.label,
          spec: _BlobSpec.forNode(node.id, 'source'),
          badge: _expandedSources.contains(node.id) ? 0 : total,
        );
        sources.add(render);
      } else if (node.isChunk) {
        if (!_chunkVisible(node, layout)) {
          continue;
        }
        chunks.add(
          _RenderNode(
            id: node.id,
            kind: 'chunk',
            center: position,
            radius: layout.radii[node.id] ?? _chunkRadius,
            color: _kindColorForNode(node, layout),
            label: node.label,
            spec: _BlobSpec.forNode(node.id, 'chunk'),
            trust: node.trust,
          ),
        );
      }
    }
    for (final CortexPerson person in data.people) {
      final Offset? position = layout.positions[person.id];
      if (position == null) {
        continue;
      }
      persons.add(
        _RenderNode(
          id: person.id,
          kind: 'person',
          center: position,
          radius: layout.radii[person.id] ?? _personRadius,
          color: layout.personColors[person.id] ?? _Candy.cyan,
          label: person.name,
          spec: _BlobSpec.forNode(person.id, 'person'),
          initials: person.initials,
        ),
      );
    }
    final List<_RenderNode> all = <_RenderNode>[
      ...sources,
      ...chunks,
      ...persons,
    ];
    return all
        .map((_RenderNode node) {
          final bool dimmed = !_matchesFilter(_ownerKeyOf(node));
          final bool selected =
              _selection != null &&
              _selection!.id == node.id &&
              _selection!.kind == node.kind;
          return _RenderNode(
            id: node.id,
            kind: node.kind,
            center: node.center,
            radius: node.radius,
            color: node.color,
            label: node.label,
            spec: node.spec,
            trust: node.trust,
            initials: node.initials,
            badge: node.badge,
            dimmed: dimmed,
            selected: selected,
          );
        })
        .toList(growable: false);
  }

  List<_RenderEdge> _buildRenderEdges(
    CortexGraphData data,
    CortexGraphLayout layout,
  ) {
    final _Selection? selection = _selection;
    String? selectedSource;
    String? selectedOwner;
    if (selection != null && selection.kind == 'chunk') {
      selectedSource = layout.chunkSources[selection.id];
      selectedOwner =
          selectedSource == null ? null : _nodeById(selectedSource)?.owner;
    }
    final List<_RenderEdge> edges = <_RenderEdge>[];
    for (final CortexGraphEdge edge in data.edges) {
      final Offset? from = layout.positions[edge.from];
      final Offset? to = layout.positions[edge.to];
      if (from == null || to == null) {
        continue;
      }
      if (!_endpointVisible(edge.from, layout) ||
          !_endpointVisible(edge.to, layout)) {
        continue;
      }
      final bool touchesSelection = selection != null &&
          (edge.from == selection.id || edge.to == selection.id);
      final bool joinsSourceToOwner = selectedSource != null &&
          (edge.from == selectedSource || edge.to == selectedSource) &&
          (edge.from == selectedOwner || edge.to == selectedOwner);
      final String fromOwner = _ownerKeyForEndpoint(edge.from);
      final String toOwner = _ownerKeyForEndpoint(edge.to);
      edges.add(
        _RenderEdge(
          from: from,
          to: to,
          fromColor: _colorForNode(edge.from, layout),
          toColor: _colorForNode(edge.to, layout),
          phase: (_hashString('${edge.from}>${edge.to}') % 628) / 100,
          related: edge.isRelated,
          dimmed: !_matchesFilter(fromOwner) || !_matchesFilter(toOwner),
          highlighted: touchesSelection || joinsSourceToOwner,
        ),
      );
    }
    return edges;
  }

  String _ownerKeyForEndpoint(String id) {
    if (_personById(id) != null) {
      return id;
    }
    return _nodeById(id)?.owner ?? 'shared';
  }

  void _fit(Size viewport) {
    final double scale =
        math.min(viewport.width, viewport.height) / _worldSize;
    final double tx = (viewport.width - _worldSize * scale) / 2;
    final double ty = (viewport.height - _worldSize * scale) / 2;
    _transform.value = Matrix4.identity()
      ..translate(tx, ty)
      ..scale(scale, scale);
    _needsFit = false;
  }

  void _handleTap(TapUpDetails details) {
    final Offset point = details.localPosition;
    _RenderNode? best;
    double bestDistance = double.infinity;
    for (final _RenderNode node in _hitNodes.reversed) {
      final double hitRadius = math.max(node.radius * 1.3, 24.0);
      final double distance = (point - node.center).distance;
      if (distance <= hitRadius && distance < bestDistance) {
        bestDistance = distance;
        best = node;
      }
    }
    if (best == null) {
      setState(() => _selection = null);
      return;
    }
    final _RenderNode hit = best;
    setState(() {
      _selection = _Selection(hit.kind, hit.id);
      if (hit.isSource) {
        if (_expandedSources.contains(hit.id)) {
          _expandedSources.remove(hit.id);
        } else {
          _expandedSources.add(hit.id);
        }
      } else if (hit.isPerson) {
        if (_foldedPeople.contains(hit.id)) {
          _foldedPeople.remove(hit.id);
        } else {
          _foldedPeople.add(hit.id);
        }
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    if (widget.query.trim().isEmpty) {
      return _hintCard();
    }
    if (_loading) {
      return const AppCard(
        padding: EdgeInsets.symmetric(horizontal: 24, vertical: 34),
        child: Row(
          children: <Widget>[
            SizedBox(
              width: 22,
              height: 22,
              child: CircularProgressIndicator(strokeWidth: 2.4),
            ),
            SizedBox(width: 14),
            Text(
              'Building the map...',
              style: TextStyle(color: AppColors.muted, fontSize: 14),
            ),
          ],
        ),
      );
    }
    if (_loadFailed) {
      return AppCard(
        color: AppColors.surfaceRaised,
        padding: const EdgeInsets.all(22),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Text(
              _unreachable
                  ? 'The workbench could not get an answer from Cortex. Nothing was drawn and no graph was invented in its place.'
                  : 'The graph did not load. Nothing was drawn and no graph was invented in its place.',
              style: const TextStyle(
                color: AppColors.muted,
                fontSize: 14,
                height: 1.55,
              ),
            ),
            const SizedBox(height: 16),
            OutlinedButton.icon(
              onPressed: _load,
              icon: const Icon(Icons.refresh, size: 18),
              label: const Text('Retry map'),
            ),
          ],
        ),
      );
    }
    final CortexGraphData? data = _data;
    if (data == null || data.nodes.isEmpty) {
      return AppCard(
        color: AppColors.surfaceRaised,
        padding: const EdgeInsets.symmetric(horizontal: 26, vertical: 34),
        child: Column(
          children: <Widget>[
            const Icon(
              Icons.bubble_chart_outlined,
              color: AppColors.accent,
              size: 34,
            ),
            const SizedBox(height: 16),
            Text(
              'No graph for "${widget.query}"',
              style: Theme.of(context).textTheme.titleLarge,
              textAlign: TextAlign.center,
            ),
            const SizedBox(height: 8),
            const Text(
              'Cortex returned no nodes under your owner scope for this query. Try different words, a source name, or a shorter phrase.',
              textAlign: TextAlign.center,
              style: TextStyle(
                color: AppColors.muted,
                fontSize: 14,
                height: 1.5,
              ),
            ),
          ],
        ),
      );
    }
    final CortexGraphLayout layout = _layout!;
    final List<_RenderNode> renderNodes = _buildRenderNodes(data, layout);
    final List<_RenderEdge> renderEdges = _buildRenderEdges(data, layout);
    _hitNodes = renderNodes;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        if (data.truncated) ...<Widget>[
          const Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Icon(Icons.info_outline, color: AppColors.warn, size: 18),
              SizedBox(width: 8),
              Expanded(
                child: Text(
                  'This map is truncated: Cortex returned only part of the graph, so some nodes and connections are not shown.',
                  style: TextStyle(
                    color: AppColors.muted,
                    fontSize: 13,
                    height: 1.45,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 14),
        ],
        if (data.people.length > 1 || data.hasSharedContent) ...<Widget>[
          _buildFilterChips(data),
          const SizedBox(height: 12),
        ],
        _buildCanvas(renderNodes, renderEdges),
        const SizedBox(height: 12),
        const Text(
          'Tap a document to break it into its pieces. Tap a profile to fold or open that whole side. Drag to pan, pinch or scroll to zoom.',
          style: TextStyle(color: _Candy.mutedLav, fontSize: 12.5),
        ),
        const SizedBox(height: 14),
        const _GraphLegend(),
        if (_selection != null) ...<Widget>[
          const SizedBox(height: 16),
          _buildDetailCard(data, layout),
        ],
      ],
    );
  }

  Widget _buildFilterChips(CortexGraphData data) {
    final List<(String, String, Color)> chips = <(String, String, Color)>[
      ('all', 'All', _Candy.pink),
      for (final CortexPerson person in data.people)
        (
          person.id,
          person.name,
          _layout?.personColors[person.id] ?? _Candy.cyan,
        ),
      if (data.hasSharedContent &&
          !data.people.any((CortexPerson p) => p.id == 'shared'))
        ('shared', 'Shared', _Candy.yellow),
    ];
    return SingleChildScrollView(
      scrollDirection: Axis.horizontal,
      child: Row(
        children: <Widget>[
          for (final (String id, String label, Color color) in chips)
            Padding(
              padding: const EdgeInsets.only(right: 8),
              child: InkWell(
                onTap: () => setState(() => _filter = id),
                borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
                child: Container(
                  padding: const EdgeInsets.symmetric(
                    horizontal: 13,
                    vertical: 6,
                  ),
                  decoration: BoxDecoration(
                    color: _filter == id
                        ? color
                        : AppColors.surfaceRaised,
                    borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
                    border: Border.all(
                      color: _filter == id
                          ? color
                          : AppColors.borderStrong,
                      width: 1.6,
                    ),
                  ),
                  child: Text(
                    label,
                    style: TextStyle(
                      color:
                          _filter == id ? _Candy.inkDark : AppColors.muted,
                      fontSize: 12.5,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                ),
              ),
            ),
        ],
      ),
    );
  }

  Widget _hintCard() {
    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.symmetric(horizontal: 26, vertical: 34),
      child: Column(
        children: <Widget>[
          const Icon(
            Icons.bubble_chart_outlined,
            color: AppColors.accent,
            size: 34,
          ),
          const SizedBox(height: 16),
          Text(
            'Nothing to map yet',
            style: Theme.of(context).textTheme.titleLarge,
          ),
          const SizedBox(height: 8),
          const Text(
            'The map draws the same query as the search above. Run a search first and the map will draw what it found.',
            textAlign: TextAlign.center,
            style: TextStyle(
              color: AppColors.muted,
              fontSize: 14,
              height: 1.5,
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildCanvas(
    List<_RenderNode> renderNodes,
    List<_RenderEdge> renderEdges,
  ) {
    return AppCard(
      padding: EdgeInsets.zero,
      color: _Candy.stageDeep,
      child: ClipRRect(
        borderRadius: BorderRadius.circular(AppGeometry.cardRadius),
        child: LayoutBuilder(
          builder: (BuildContext context, BoxConstraints stageConstraints) {
            return AspectRatio(
              aspectRatio: _stageAspect(stageConstraints.maxWidth),
              child: LayoutBuilder(
                builder: (BuildContext context, BoxConstraints constraints) {
              if (_needsFit) {
                WidgetsBinding.instance.addPostFrameCallback((_) {
                  if (mounted) {
                    _fit(constraints.biggest);
                  }
                });
              }
              return InteractiveViewer(
                transformationController: _transform,
                minScale: 0.15,
                maxScale: 3.5,
                boundaryMargin: const EdgeInsets.all(120),
                child: SizedBox(
                  width: _worldSize,
                  height: _worldSize,
                  child: GestureDetector(
                    behavior: HitTestBehavior.opaque,
                    onTapUp: _handleTap,
                    child: AnimatedBuilder(
                      animation: _transform,
                      builder: (BuildContext context, Widget? child) {
                        final double scale =
                            _transform.value.getMaxScaleOnAxis();
                        return CustomPaint(
                          size: const Size(_worldSize, _worldSize),
                          painter: _GraphPainter(
                            nodes: renderNodes,
                            edges: renderEdges,
                            avatarImages: _avatarImages,
                            time: _time,
                            showSourceLabels: scale >= 0.30,
                            showChunkLabels: scale >= 0.45,
                          ),
                        );
                      },
                    ),
                  ),
                ),
              );
                },
              ),
            );
          },
        ),
      ),
    );
  }

  // The stage opens up with the width it is given: square on
  // phones, a wide stage on desktop so the brain uses the full
  // content width. The world itself is square and the fit math
  // centers it, so a wider stage only adds air at the sides.
  double _stageAspect(double width) {
    if (width >= 900) {
      return 16 / 10;
    }
    if (width >= 640) {
      return 4 / 3;
    }
    return 1;
  }

  Widget _buildDetailCard(
    CortexGraphData data,
    CortexGraphLayout layout,
  ) {
    final _Selection selection = _selection!;
    if (selection.kind == 'person') {
      final CortexPerson? person = _personById(selection.id);
      if (person == null) {
        return const SizedBox.shrink();
      }
      final Color color = layout.personColors[person.id] ?? _Candy.cyan;
      final int sourceCount = data.nodes
          .where(
            (CortexGraphNode node) =>
                node.isSource && node.owner == person.id,
          )
          .length;
      final int connections = data.edges
          .where(
            (CortexGraphEdge edge) =>
                edge.from == person.id || edge.to == person.id,
          )
          .length;
      final bool folded = _foldedPeople.contains(person.id);
      return AppCard(
        color: _Candy.panel,
        padding: const EdgeInsets.all(20),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Expanded(
                  child: Wrap(
                    spacing: 8,
                    runSpacing: 8,
                    children: <Widget>[
                      StatusChip(
                        label: person.name,
                        color: color,
                        backgroundColor: color.withAlpha(38),
                        icon: Icons.person_outline,
                      ),
                      const StatusChip(
                        label: 'Profile hub',
                        color: _Candy.textLav,
                        backgroundColor: AppColors.surfaceSoft,
                        icon: Icons.hub_outlined,
                      ),
                    ],
                  ),
                ),
                IconButton(
                  onPressed: () => setState(() => _selection = null),
                  icon: const Icon(Icons.close, size: 20),
                  tooltip: 'Clear selection',
                ),
              ],
            ),
            const SizedBox(height: 6),
            Text(
              person.name,
              style: const TextStyle(
                color: AppColors.text,
                fontSize: 17,
                fontWeight: FontWeight.w700,
              ),
            ),
            const SizedBox(height: 8),
            Text(
              '$sourceCount ${sourceCount == 1 ? 'document' : 'documents'} on this map, $connections connections. '
              '${folded ? 'This side is folded. Tap the profile again to open it.' : 'Tap the profile again to fold this whole side.'}',
              style: const TextStyle(
                color: _Candy.mutedLav,
                fontSize: 13,
                height: 1.5,
              ),
            ),
          ],
        ),
      );
    }
    final CortexGraphNode? node = _nodeById(selection.id);
    if (node == null) {
      return const SizedBox.shrink();
    }
    if (selection.kind == 'source') {
      final CortexPerson? owner = _personById(node.owner);
      final Color ownerColor = _colorForOwner(node.owner, layout);
      final int childCount = layout.chunkSources.values
          .where((String sourceId) => sourceId == node.id)
          .length;
      final int pieces = math.max(childCount, node.count);
      final bool expanded = _expandedSources.contains(node.id);
      return AppCard(
        color: _Candy.panel,
        padding: const EdgeInsets.all(20),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Expanded(
                  child: Wrap(
                    spacing: 8,
                    runSpacing: 8,
                    children: <Widget>[
                      StatusChip(
                        label: owner?.name ?? 'Shared',
                        color: ownerColor,
                        backgroundColor: ownerColor.withAlpha(38),
                        icon: Icons.person_outline,
                      ),
                      const StatusChip(
                        label: 'Source document',
                        color: _Candy.textLav,
                        backgroundColor: AppColors.surfaceSoft,
                        icon: Icons.description_outlined,
                      ),
                    ],
                  ),
                ),
                IconButton(
                  onPressed: () => setState(() => _selection = null),
                  icon: const Icon(Icons.close, size: 20),
                  tooltip: 'Clear selection',
                ),
              ],
            ),
            const SizedBox(height: 6),
            SelectableText(
              node.label,
              style: const TextStyle(
                color: AppColors.text,
                fontSize: 15,
                height: 1.55,
              ),
            ),
            const SizedBox(height: 10),
            Text(
              pieces > 0
                  ? '$pieces ${pieces == 1 ? 'piece' : 'pieces'} under this document. ${expanded ? 'Tap the document again to fold them back in.' : 'Tap the document to break it into its pieces.'}'
                  : 'No pieces under this document on this map.',
              style: const TextStyle(
                color: _Candy.mutedLav,
                fontSize: 13,
                height: 1.5,
              ),
            ),
          ],
        ),
      );
    }
    final _GraphTrust trust = _GraphTrust.forTrust(node.trust);
    final String? sourceId = layout.chunkSources[node.id];
    final CortexGraphNode? source =
        sourceId == null ? null : _nodeById(sourceId);
    final CortexPerson? owner = _personById(node.owner);
    final Color ownerColor = _colorForOwner(node.owner, layout);
    return AppCard(
      color: _Candy.panel,
      padding: const EdgeInsets.all(20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Expanded(
                child: Wrap(
                  spacing: 8,
                  runSpacing: 8,
                  children: <Widget>[
                    StatusChip(
                      label: trust.label,
                      color: trust.color,
                      backgroundColor: trust.backgroundColor,
                      icon: trust.icon,
                    ),
                    if (node.isAiGenerated)
                      const StatusChip(
                        label: 'AI generated',
                        color: _Candy.trustAi,
                        backgroundColor: AppColors.accent2Soft,
                        icon: Icons.smart_toy_outlined,
                      ),
                    StatusChip(
                      label: owner?.name ?? 'Shared',
                      color: ownerColor,
                      backgroundColor: ownerColor.withAlpha(38),
                      icon: Icons.person_outline,
                    ),
                  ],
                ),
              ),
              IconButton(
                onPressed: () => setState(() => _selection = null),
                icon: const Icon(Icons.close, size: 20),
                tooltip: 'Clear selection',
              ),
            ],
          ),
          const SizedBox(height: 6),
          SelectableText(
            node.label,
            style: const TextStyle(
              color: AppColors.text,
              fontSize: 15,
              height: 1.55,
            ),
          ),
          if (source != null) ...<Widget>[
            const SizedBox(height: 12),
            Text(
              'Source: ${source.label}',
              style: const TextStyle(
                color: _Candy.mutedLav,
                fontSize: 12.5,
                height: 1.4,
              ),
            ),
          ],
          if (!node.isVerified) ...<Widget>[
            const SizedBox(height: 12),
            const Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Icon(
                  Icons.warning_amber_outlined,
                  color: AppColors.warn,
                  size: 17,
                ),
                SizedBox(width: 8),
                Expanded(
                  child: Text(
                    'Not verified. Do not treat this as fact.',
                    style: TextStyle(
                      color: AppColors.warn,
                      fontSize: 12.5,
                      fontWeight: FontWeight.w700,
                      height: 1.4,
                    ),
                  ),
                ),
              ],
            ),
          ],
        ],
      ),
    );
  }
}

Future<ui.Image?> _decodeImage(Uint8List bytes) async {
  try {
    final ui.Codec codec = await ui.instantiateImageCodec(bytes);
    final ui.FrameInfo frame = await codec.getNextFrame();
    return frame.image;
  } catch (_) {
    return null;
  }
}
