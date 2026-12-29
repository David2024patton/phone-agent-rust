// Run detail walk: part of the run detail library
// (modularity lane, Lane 8, Critic 8, record 65).
part of '../runs_detail.dart';

// The live walk: real screenshots of the run's page at desktop,
// tablet, and phone widths, captured by the walker when the run
// ingested (PLAN S13, TODO T-E.4). The section loads lazily when
// the detail opens and renders nothing at all unless the walk has
// something honest to say: a failed screenshots fetch and a run
// with no walk record (status none, which text and repo runs
// always report) leave the report exactly as it was. When it does
// render, it brings its own trailing spacing, so the surrounding
// layout is unchanged either way.
class _LiveWalkSection extends StatefulWidget {
  const _LiveWalkSection({
    required this.apiClient,
    required this.runId,
    this.autoCollapse = false,
  });

  final RunsApiClient apiClient;
  final String runId;
  final bool autoCollapse;

  @override
  State<_LiveWalkSection> createState() => _LiveWalkSectionState();
}

class _LiveWalkSectionState extends State<_LiveWalkSection> {
  RunWalk? _walk;
  bool _settled = false;
  final Map<String, Future<Uint8List>> _shotBytes =
      <String, Future<Uint8List>>{};

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    try {
      final RunWalk walk = await widget.apiClient.getScreenshots(widget.runId);
      if (!mounted) {
        return;
      }
      if (walk.isDone) {
        for (final RunShot shot in walk.shots) {
          _shotBytes[shot.name] =
              widget.apiClient.getScreenshot(widget.runId, shot.name);
        }
      }
      setState(() {
        _walk = walk;
        _settled = true;
      });
    } catch (_) {
      // A failed screenshots fetch renders nothing, never an
      // error box in the report.
      if (mounted) {
        setState(() => _settled = true);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final RunWalk? walk = _walk;
    if (!_settled || walk == null) {
      return const SizedBox.shrink();
    }
    if (walk.isUnavailable) {
      return Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          _WalkUnavailableLine(walk: walk),
          const SizedBox(height: 20),
        ],
      );
    }
    if (!walk.isDone || walk.shots.isEmpty) {
      return const SizedBox.shrink();
    }
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        _WalkCard(
          walk: walk,
          shotBytes: _shotBytes,
          initiallyExpanded: !widget.autoCollapse,
        ),
        const SizedBox(height: 20),
      ],
    );
  }
}

// The one honest line an attempted-but-failed walk leaves in the
// report: plain muted text, never an error banner.
class _WalkUnavailableLine extends StatelessWidget {
  const _WalkUnavailableLine({required this.walk});

  final RunWalk walk;

  @override
  Widget build(BuildContext context) {
    final String url = walk.finalUrl.trim();
    return Row(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        const Icon(Icons.info_outline, color: AppColors.muted, size: 17),
        const SizedBox(width: 8),
        Expanded(
          child: Text(
            url.isEmpty
                ? 'The live walk could not be completed for this run.'
                : 'The live walk could not be completed for this run. Attempted URL: $url',
            style: const TextStyle(
              color: AppColors.muted,
              fontSize: 13.5,
              height: 1.5,
            ),
          ),
        ),
      ],
    );
  }
}

// The completed walk: where the walker landed, the page title it
// read, then the screenshots. Landscape captures (desktop) read
// full width; portrait captures (tablet, phone) share a row.
class _WalkCard extends StatefulWidget {
  const _WalkCard({
    required this.walk,
    required this.shotBytes,
    this.initiallyExpanded = true,
  });

  final RunWalk walk;
  final Map<String, Future<Uint8List>> shotBytes;
  final bool initiallyExpanded;

  @override
  State<_WalkCard> createState() => _WalkCardState();
}

class _WalkCardState extends State<_WalkCard> {
  late bool _expanded = widget.initiallyExpanded;

  @override
  Widget build(BuildContext context) {
    final RunWalk walk = widget.walk;
    final List<RunShot> landscape = walk.shots
        .where((RunShot shot) => shot.width >= shot.height)
        .toList(growable: false);
    final List<RunShot> portrait = walk.shots
        .where((RunShot shot) => shot.width < shot.height)
        .toList(growable: false);
    final String viewportsSummary = walk.shots
        .map((RunShot s) => walkViewportLabel(s.name))
        .join(', ');
    return AppCard(
      padding: const EdgeInsets.all(20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          GestureDetector(
            behavior: HitTestBehavior.opaque,
            onTap: () => setState(() => _expanded = !_expanded),
            child: Row(
              children: <Widget>[
                const Icon(
                  Icons.public_outlined,
                  color: AppColors.accent2,
                  size: 22,
                ),
                const SizedBox(width: 10),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: <Widget>[
                      Text(
                        'Live walk',
                        style: Theme.of(context).textTheme.titleLarge,
                      ),
                      const SizedBox(height: 2),
                      Text(
                        '${walk.shots.length} viewports ($viewportsSummary)',
                        style: const TextStyle(
                          color: AppColors.muted,
                          fontSize: 12,
                        ),
                      ),
                    ],
                  ),
                ),
                TextButton.icon(
                  onPressed: () => setState(() => _expanded = !_expanded),
                  icon: Icon(
                    _expanded ? Icons.expand_less : Icons.expand_more,
                    size: 18,
                  ),
                  label: Text(
                      _expanded ? 'Hide screenshots' : 'Show screenshots'),
                ),
              ],
            ),
          ),
          if (_expanded) ...<Widget>[
            if (walk.pageTitle.trim().isNotEmpty) ...<Widget>[
              const SizedBox(height: 12),
              Text(
                walk.pageTitle.trim(),
                style: Theme.of(context).textTheme.titleMedium,
              ),
            ],
            if (walk.finalUrl.trim().isNotEmpty) ...<Widget>[
              const SizedBox(height: 4),
              SelectableText(
                walk.finalUrl.trim(),
                style: const TextStyle(
                  color: AppColors.muted,
                  fontSize: 12.5,
                  height: 1.4,
                ),
              ),
            ],
            const SizedBox(height: 16),
            for (int i = 0; i < landscape.length; i++) ...<Widget>[
              if (i > 0) const SizedBox(height: 16),
              _ShotTile(
                shot: landscape[i],
                bytes: widget.shotBytes[landscape[i].name],
              ),
            ],
            if (portrait.isNotEmpty) ...<Widget>[
              if (landscape.isNotEmpty) const SizedBox(height: 16),
              Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  for (int i = 0; i < portrait.length; i++) ...<Widget>[
                    if (i > 0) const SizedBox(width: 12),
                    Expanded(
                      child: _ShotTile(
                        shot: portrait[i],
                        bytes: widget.shotBytes[portrait[i].name],
                      ),
                    ),
                  ],
                ],
              ),
            ],
          ],
        ],
      ),
    );
  }
}

// One screenshot with its viewport label. The bytes arrive
// authenticated (see RunsApiClient.getScreenshot) and render
// from memory; tapping the image opens the popup viewer.
class _ShotTile extends StatelessWidget {
  const _ShotTile({required this.shot, required this.bytes});

  final RunShot shot;
  final Future<Uint8List>? bytes;

  @override
  Widget build(BuildContext context) {
    final double ratio = shot.height > 0 ? shot.width / shot.height : 16 / 9;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Text(
          '${walkViewportLabel(shot.name)} (${shot.width}x${shot.height})',
          style: const TextStyle(
            color: AppColors.muted,
            fontSize: 11,
            fontWeight: FontWeight.w700,
            letterSpacing: 0.7,
          ),
        ),
        const SizedBox(height: 6),
        Container(
          decoration: BoxDecoration(
            border: Border.all(
              color: AppColors.border,
              width: AppGeometry.cardBorderWidth,
            ),
            borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
            color: AppColors.surfaceSoft,
          ),
          child: ClipRRect(
            borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
            child: AspectRatio(
              aspectRatio: ratio,
              child: bytes == null
                  ? const _ShotPlaceholder()
                  : FutureBuilder<Uint8List>(
                      future: bytes,
                      builder:
                          (BuildContext context, AsyncSnapshot<Uint8List> snap) {
                        if (snap.hasData) {
                          final Uint8List data = snap.data!;
                          return GestureDetector(
                            onTap: () => _openShotViewer(context, shot, data),
                            child: Image.memory(data, fit: BoxFit.contain),
                          );
                        }
                        if (snap.hasError) {
                          return const _ShotPlaceholder();
                        }
                        return const Center(
                          child: SizedBox(
                            width: 22,
                            height: 22,
                            child: CircularProgressIndicator(strokeWidth: 2.4),
                          ),
                        );
                      },
                    ),
            ),
          ),
        ),
      ],
    );
  }
}

// The quiet stand-in a tile shows when its screenshot bytes could
// not be loaded: the report stays clean rather than erroring.
class _ShotPlaceholder extends StatelessWidget {
  const _ShotPlaceholder();

  @override
  Widget build(BuildContext context) {
    return const Center(
      child: Text(
        'Screenshot unavailable',
        style: TextStyle(color: AppColors.muted, fontSize: 12.5),
      ),
    );
  }
}

// Viewer for one screenshot: the same authenticated bytes the
// tile renders, with pan and zoom from InteractiveViewer, in the
// shared popup with the screenshot inside a card. The popup
// supplies the close control, so the viewer carries none of its
// own. The viewer box is height-bounded because the popup
// scrolls its card: an unbounded InteractiveViewer would take
// the whole scroll extent and leave nothing to pan against.
void _openShotViewer(BuildContext context, RunShot shot, Uint8List bytes) {
  showAppPopup<void>(
    context,
    maxWidth: 880,
    child: AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(16),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          Text(
            '${walkViewportLabel(shot.name)} (${shot.width}x${shot.height})',
            style: const TextStyle(
              color: AppColors.text,
              fontSize: 14,
              fontWeight: FontWeight.w700,
            ),
          ),
          const SizedBox(height: 12),
          SizedBox(
            height: MediaQuery.sizeOf(context).height * 0.6,
            child: InteractiveViewer(
              child: Center(
                child: Image.memory(bytes, fit: BoxFit.contain),
              ),
            ),
          ),
        ],
      ),
    ),
  );
}
