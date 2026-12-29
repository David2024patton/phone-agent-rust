import 'package:flutter/material.dart';

import '../theme/app_theme.dart';
import 'app_card.dart';
import 'app_popup.dart';

// One piece of front-page content: a short label on the tile, the
// full text behind a tap. The surface stays short on purpose; the
// detail lives in the popup, never in a long page.
class TileItem {
  const TileItem({
    required this.title,
    required this.body,
    this.number,
    this.icon,
    this.image,
  });

  final String title;
  final String body;
  final String? number;
  final IconData? icon;

  // Poster art for the tile's picture band, an asset path. Tiles
  // with a poster lead with the picture, the way the alphaflux.net
  // tiles do; the step number rides on the poster as a badge.
  final String? image;
}

// A named row of chunky tiles scrolling sideways, in the
// streaming-app arrangement: the row title on the left, round
// arrow buttons on the right, tiles underneath. Tapping a tile
// opens its full text as a popup over the page.
class TileRow extends StatefulWidget {
  const TileRow({super.key, required this.title, required this.items});

  final String title;
  final List<TileItem> items;

  @override
  State<TileRow> createState() => _TileRowState();
}

class _TileRowState extends State<TileRow> {
  final ScrollController _controller = ScrollController();

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  void _scrollBy(double delta) {
    if (!_controller.hasClients) {
      return;
    }
    final double target = (_controller.offset + delta).clamp(
      0.0,
      _controller.position.maxScrollExtent,
    );
    _controller.animateTo(
      target,
      duration: const Duration(milliseconds: 320),
      curve: Curves.easeOut,
    );
  }

  @override
  Widget build(BuildContext context) {
    final bool phone = MediaQuery.sizeOf(context).width < 700;
    final bool hasPosters =
        widget.items.any((TileItem item) => item.image != null);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Row(
          children: <Widget>[
            Expanded(
              child: Text(
                widget.title,
                style: Theme.of(context)
                    .textTheme
                    .headlineMedium
                    ?.copyWith(fontSize: phone ? 21 : null),
              ),
            ),
            _RoundArrow(
              icon: Icons.chevron_left,
              tooltip: 'Scroll ${widget.title} back',
              onTap: () => _scrollBy(-520),
            ),
            const SizedBox(width: 10),
            _RoundArrow(
              icon: Icons.chevron_right,
              tooltip: 'Scroll ${widget.title} forward',
              onTap: () => _scrollBy(520),
            ),
          ],
        ),
        SizedBox(height: phone ? 12 : 16),
        SizedBox(
          height: hasPosters ? (phone ? 214 : 254) : (phone ? 168 : 196),
          child: ListView.separated(
            controller: _controller,
            scrollDirection: Axis.horizontal,
            // Room on the right and bottom so the last tile's hard
            // shadow is not clipped by the list viewport.
            padding: const EdgeInsets.only(right: 10, bottom: 10),
            itemCount: widget.items.length,
            separatorBuilder: (BuildContext context, int index) =>
                const SizedBox(width: 14),
            itemBuilder: (BuildContext context, int index) =>
                _Tile(item: widget.items[index]),
          ),
        ),
      ],
    );
  }
}

class _RoundArrow extends StatelessWidget {
  const _RoundArrow({
    required this.icon,
    required this.tooltip,
    required this.onTap,
  });

  final IconData icon;
  final String tooltip;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return Tooltip(
      message: tooltip,
      child: GestureDetector(
        onTap: onTap,
        // The fill color lives in the decoration: over a transparent
        // decoration the black hard shadow would bleed through the
        // circle's whole interior.
        child: Container(
          width: MediaQuery.sizeOf(context).width < 700 ? 40 : 46,
          height: MediaQuery.sizeOf(context).width < 700 ? 40 : 46,
          decoration: BoxDecoration(
            color: AppColors.surfaceRaised,
            shape: BoxShape.circle,
            border: Border.all(
              color: AppColors.borderStrong,
              width: AppGeometry.controlBorderWidth,
            ),
            boxShadow: const <BoxShadow>[AppGeometry.hardShadowSmall],
          ),
          child: Icon(icon, color: AppColors.text, size: MediaQuery.sizeOf(context).width < 700 ? 22 : 26),
        ),
      ),
    );
  }
}

class _Tile extends StatelessWidget {
  const _Tile({required this.item});

  final TileItem item;

  @override
  Widget build(BuildContext context) {
    final bool phone = MediaQuery.sizeOf(context).width < 700;
    return SizedBox(
      width: phone ? 198 : 240,
      child: GestureDetector(
        onTap: () => showTileDetail(context, item),
        child: AppCard(
          padding: EdgeInsets.all(phone ? 14 : 20),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              if (item.image != null) ...<Widget>[
                Stack(
                  children: <Widget>[
                    ClipRRect(
                      borderRadius: BorderRadius.circular(16),
                      child: Image.asset(
                        item.image!,
                        width: double.infinity,
                        height: phone ? 94 : 116,
                        fit: BoxFit.cover,
                      ),
                    ),
                    if (item.number != null)
                      Positioned(
                        left: 8,
                        bottom: 8,
                        child: Container(
                          padding: const EdgeInsets.symmetric(
                            horizontal: 9,
                            vertical: 4,
                          ),
                          decoration: BoxDecoration(
                            color: AppColors.background.withAlpha(224),
                            borderRadius: BorderRadius.circular(
                              AppGeometry.pillRadius,
                            ),
                            border: Border.all(
                              color: AppColors.accent,
                              width: 1.5,
                            ),
                          ),
                          child: Text(
                            item.number!,
                            style: const TextStyle(
                              color: AppColors.accent,
                              fontSize: 13,
                              fontWeight: FontWeight.w900,
                              letterSpacing: 1,
                            ),
                          ),
                        ),
                      ),
                  ],
                ),
                const SizedBox(height: 12),
              ] else if (item.number != null)
                Text(
                  item.number!,
                  style: const TextStyle(
                    color: AppColors.accent,
                    fontSize: 30,
                    fontWeight: FontWeight.w900,
                    letterSpacing: 1,
                  ),
                )
              else if (item.icon != null)
                Container(
                  width: 44,
                  height: 44,
                  decoration: BoxDecoration(
                    color: AppColors.accentSoft,
                    borderRadius:
                        BorderRadius.circular(AppGeometry.panelRadius),
                    border: Border.all(
                      color: AppColors.accent,
                      width: AppGeometry.controlBorderWidth,
                    ),
                  ),
                  child: Icon(item.icon, color: AppColors.text, size: 22),
                ),
              if (item.image == null) const SizedBox(height: 12),
              Text(
                item.title,
                maxLines: item.image != null ? 2 : 3,
                overflow: TextOverflow.ellipsis,
                style: Theme.of(context)
                    .textTheme
                    .titleLarge
                    ?.copyWith(fontSize: phone ? 17 : null),
              ),
            ],
          ),
        ),
      ),
    );
  }
}

// The quick-view popup: the tile's full text over the page, in
// the shared popup scaffold on an AppCard. The scaffold's X is
// the only close control; nothing else competes with the text.
Future<void> showTileDetail(BuildContext context, TileItem item) {
  return showAppPopup<void>(
    context,
    child: AppCard(
      padding: const EdgeInsets.all(26),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.start,
        children: <Widget>[
          if (item.image != null) ...<Widget>[
            ClipRRect(
              borderRadius: BorderRadius.circular(16),
              child: Image.asset(
                item.image!,
                width: double.infinity,
                height: 160,
                fit: BoxFit.cover,
              ),
            ),
            const SizedBox(height: 18),
          ],
          if (item.image == null && item.number != null)
            Text(
              item.number!,
              style: const TextStyle(
                color: AppColors.accent,
                fontSize: 30,
                fontWeight: FontWeight.w900,
                letterSpacing: 1,
              ),
            )
          else if (item.image == null && item.icon != null)
            Icon(item.icon, color: AppColors.accent, size: 30),
          const SizedBox(height: 12),
          Text(
            item.title,
            style: Theme.of(context).textTheme.headlineMedium,
          ),
          const SizedBox(height: 12),
          Text(
            item.body,
            style: Theme.of(context).textTheme.bodyLarge,
          ),
        ],
      ),
    ),
  );
}
