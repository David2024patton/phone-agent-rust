import 'package:flutter/material.dart';

import '../../refresh/app_refresher.dart';
import '../../theme/app_theme.dart';
import '../../widgets/app_card.dart';
import '../../widgets/brand_mark.dart';
import '../../widgets/front_header.dart';
import '../../widgets/pull_refresh.dart';
import '../../widgets/tile_row.dart';

// Public landing in the exact streaming-app arrangement David
// picked from alphaflux.net, wearing this product's candy palette:
// a slim header with a pill action and category pills, one hero
// panel with one supporting line, then named rows of chunky tiles
// scrolling sideways. Detail lives in popups behind tile taps,
// never in long pages. The signed-in work screens are tools and
// keep their own layout.
class LandingScreen extends StatefulWidget {
  const LandingScreen({
    super.key,
    required this.setupOpen,
    required this.onLogin,
    required this.onSetup,
  });

  final bool setupOpen;
  final VoidCallback onLogin;
  final VoidCallback onSetup;

  @override
  State<LandingScreen> createState() => _LandingScreenState();
}

class _LandingScreenState extends State<LandingScreen> {
  final ScrollController _pageController = ScrollController();
  final GlobalKey _flowKey = GlobalKey();
  final GlobalKey _trustKey = GlobalKey();
  int _navIndex = 0;

  @override
  void dispose() {
    _pageController.dispose();
    super.dispose();
  }

  void _scrollTo(GlobalKey key) {
    final BuildContext? target = key.currentContext;
    if (target == null) {
      return;
    }
    Scrollable.ensureVisible(
      target,
      duration: const Duration(milliseconds: 380),
      curve: Curves.easeOut,
      alignment: 0.04,
    );
  }

  void _scrollHome() {
    if (_pageController.hasClients) {
      _pageController.animateTo(
        0,
        duration: const Duration(milliseconds: 380),
        curve: Curves.easeOut,
      );
    }
    setState(() => _navIndex = 0);
  }

  void _onNavSelected(int index) {
    if (index == 2) {
      widget.onLogin();
      return;
    }
    if (index == 1) {
      setState(() => _navIndex = 1);
      _scrollTo(_flowKey);
      return;
    }
    _scrollHome();
  }

  @override
  Widget build(BuildContext context) {
    final bool phone = MediaQuery.sizeOf(context).width < 700;
    return Scaffold(
      body: Stack(
        children: <Widget>[
          const Positioned.fill(child: _LandingBackdrop()),
          SafeArea(
            // The landing holds no data to reload, so its pull is a
            // full cache-clearing reload of this same page.
            child: PullRefresh(
              onRefresh: AppRefresher.forceReload,
              child: SingleChildScrollView(
                controller: _pageController,
                physics: const AlwaysScrollableScrollPhysics(),
                padding:
                    EdgeInsets.symmetric(horizontal: phone ? 14 : 20, vertical: phone ? 16 : 20),
                child: Center(
                  child: ConstrainedBox(
                    constraints: const BoxConstraints(maxWidth: 1160),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: <Widget>[
                        FrontHeader(
                          primaryLabel: 'Log in',
                          onPrimary: widget.onLogin,
                          pills: <FrontPill>[
                            FrontPill(
                              label: 'How it works',
                              icon: Icons.play_circle_outline,
                              onTap: () => _scrollTo(_flowKey),
                            ),
                            FrontPill(
                              label: 'Panel of five',
                              icon: Icons.groups_outlined,
                              onTap: () => _scrollTo(_flowKey),
                            ),
                            FrontPill(
                              label: 'Evidence gate',
                              icon: Icons.fact_check_outlined,
                              onTap: () => _scrollTo(_flowKey),
                            ),
                            FrontPill(
                              label: 'Why trust it',
                              icon: Icons.shield_outlined,
                              onTap: () => _scrollTo(_trustKey),
                            ),
                          ],
                        ),
                        SizedBox(height: phone ? 20 : 28),
                        AppCard(
                          hero: true,
                          padding: EdgeInsets.all(phone ? 20 : 28),
                          child: _Hero(
                            setupOpen: widget.setupOpen,
                            onLogin: widget.onLogin,
                            onSetup: widget.onSetup,
                          ),
                        ),
                        SizedBox(height: phone ? 30 : 44),
                        KeyedSubtree(
                          key: _flowKey,
                          child: const TileRow(
                            title: 'How a run flows',
                            items: _flowItems,
                          ),
                        ),
                        SizedBox(height: phone ? 26 : 36),
                        KeyedSubtree(
                          key: _trustKey,
                          child: const TileRow(
                            title: 'Why you can trust it',
                            items: _trustItems,
                          ),
                        ),
                        SizedBox(height: phone ? 26 : 36),
                        const _LandingFooter(),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
      bottomNavigationBar: phone
          ? Container(
              decoration: const BoxDecoration(
                border: Border(
                  top: BorderSide(
                    color: AppColors.navBorder,
                    width: AppGeometry.cardBorderWidth,
                  ),
                ),
              ),
              child: NavigationBar(
                selectedIndex: _navIndex,
                onDestinationSelected: _onNavSelected,
                destinations: const <NavigationDestination>[
                  NavigationDestination(
                    icon: Icon(Icons.home_outlined),
                    selectedIcon: Icon(Icons.home),
                    label: 'Home',
                  ),
                  NavigationDestination(
                    icon: Icon(Icons.grid_view_outlined),
                    selectedIcon: Icon(Icons.grid_view),
                    label: 'Browse',
                  ),
                  NavigationDestination(
                    icon: Icon(Icons.login_outlined),
                    selectedIcon: Icon(Icons.login),
                    label: 'Log in',
                  ),
                ],
              ),
            )
          : null,
    );
  }
}

// The run, step by step: the tile shows the step, the popup behind
// the tap carries the step's full text.
const List<TileItem> _flowItems = <TileItem>[
  TileItem(
    number: '01',
    image: 'assets/images/flow-ingest.jpg',
    title: 'Ingest',
    body: 'Repository links and documents enter a controlled intake path.',
  ),
  TileItem(
    number: '02',
    image: 'assets/images/flow-flatten.jpg',
    title: 'Flatten',
    body: 'Source material is normalized into searchable Cortex chunks.',
  ),
  TileItem(
    number: '03',
    image: 'assets/images/flow-panel.jpg',
    title: 'Panel of five',
    body: 'Five identical critics inspect the full spectrum independently.',
  ),
  TileItem(
    number: '04',
    image: 'assets/images/flow-gate.jpg',
    title: 'Evidence gate',
    body: 'A finding survives only when the evidence supports it.',
  ),
  TileItem(
    number: '05',
    image: 'assets/images/flow-consensus.jpg',
    title: 'Consensus sort',
    body: 'Agreement across the panel sets the order and confidence.',
  ),
  TileItem(
    number: '06',
    image: 'assets/images/flow-export.jpg',
    title: 'Export',
    body: 'Reports leave as text, Markdown, or PDF with progress visible.',
  ),
];

// The trust facts as tiles, including the three stat chips the
// hero used to carry. Popup text reuses the product's own copy.
const List<TileItem> _trustItems = <TileItem>[
  TileItem(
    icon: Icons.groups_outlined,
    image: 'assets/images/trust-critics.jpg',
    title: '5 identical critics',
    body:
        'Five identical full spectrum critics run over the same material, and each one inspects the full spectrum independently.',
  ),
  TileItem(
    icon: Icons.fact_check_outlined,
    image: 'assets/images/trust-evidence.jpg',
    title: 'Evidence or it drops',
    body:
        'Findings pass an evidence gate. A finding survives only when the evidence supports it.',
  ),
  TileItem(
    icon: Icons.badge_outlined,
    image: 'assets/images/trust-passport.jpg',
    title: 'Knowledge carries its passport',
    body:
        'Owner, ingest date, source kind, and trust state travel with the record. Material written by an AI starts unverified, and scripts earn proven status only by running.',
  ),
  TileItem(
    icon: Icons.ios_share_outlined,
    image: 'assets/images/trust-exports.jpg',
    title: 'TXT, MD, PDF exports',
    body: 'Reports leave as text, Markdown, or PDF with progress visible.',
  ),
];

class _LandingBackdrop extends StatelessWidget {
  const _LandingBackdrop();

  @override
  Widget build(BuildContext context) {
    return const CustomPaint(painter: _BackdropPainter());
  }
}

class _BackdropPainter extends CustomPainter {
  const _BackdropPainter();

  @override
  void paint(Canvas canvas, Size size) {
    // Soft HUD glows: cyan top right, magenta bottom left.
    _glow(
      canvas,
      Offset(size.width * 0.96, -50),
      340,
      AppColors.accent.withAlpha(36),
    );
    _glow(
      canvas,
      Offset(-50, size.height + 50),
      360,
      AppColors.accent2.withAlpha(30),
    );

    final Paint line = Paint()
      ..color = AppColors.border.withAlpha(48)
      ..strokeWidth = 1;
    const double step = 28;
    for (double x = step; x < size.width; x += step) {
      canvas.drawLine(Offset(x, 0), Offset(x, size.height), line);
    }
    for (double y = step; y < size.height; y += step) {
      canvas.drawLine(Offset(0, y), Offset(size.width, y), line);
    }
  }

  void _glow(Canvas canvas, Offset center, double radius, Color color) {
    final Rect rect = Rect.fromCircle(center: center, radius: radius);
    final Paint paint = Paint()
      ..shader = RadialGradient(
        colors: <Color>[color, color.withAlpha(0)],
      ).createShader(rect);
    canvas.drawCircle(center, radius, paint);
  }

  @override
  bool shouldRepaint(covariant _BackdropPainter oldDelegate) => false;
}

class _Hero extends StatelessWidget {
  const _Hero({
    required this.setupOpen,
    required this.onLogin,
    required this.onSetup,
  });

  final bool setupOpen;
  final VoidCallback onLogin;
  final VoidCallback onSetup;

  @override
  Widget build(BuildContext context) {
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        final double headlineSize = constraints.maxWidth >= 560 ? 52 : (constraints.maxWidth >= 340 ? 33 : 30);
        final bool phone = MediaQuery.sizeOf(context).width < 700;
        final bool wide = constraints.maxWidth >= 620;
        final Widget setupButton = OutlinedButton(
          onPressed: onSetup,
          style: OutlinedButton.styleFrom(
            foregroundColor: AppColors.accent2Text,
            side: const BorderSide(color: AppColors.accent2),
          ),
          child: const Text('Create the admin account'),
        );
        // The setup button arrives with an async status check; its
        // space stays reserved so the page never shifts under the
        // reader when the answer lands.
        final Widget setupSlot = Visibility(
          visible: setupOpen,
          maintainSize: true,
          maintainAnimation: true,
          maintainState: true,
          child: wide
              ? setupButton
              : SizedBox(width: double.infinity, child: setupButton),
        );
        final Widget loginButton = ElevatedButton(
          onPressed: onLogin,
          child: const Text('Log in'),
        );
        return Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            ClipRRect(
              borderRadius: BorderRadius.circular(AppGeometry.artRadius),
              child: Image.asset(
                'assets/images/hero-panel.jpg',
                width: double.infinity,
                height: phone ? 148 : 196,
                fit: BoxFit.cover,
              ),
            ),
            SizedBox(height: phone ? 18 : 24),
            const _PanelStatusChip(),
            SizedBox(height: phone ? 16 : 24),
            Text.rich(
              TextSpan(
                children: <TextSpan>[
                  const TextSpan(text: 'Five identical critics.\n'),
                  TextSpan(
                    text: 'One workbench.',
                    style: TextStyle(color: AppColors.accent),
                  ),
                ],
              ),
              style: Theme.of(context).textTheme.displayMedium?.copyWith(
                    fontSize: headlineSize,
                    height: 1.05,
                  ),
            ),
            SizedBox(height: phone ? 14 : 20),
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 650),
              child: Text(
                'Drop a repository link or upload documents, and a panel of five identical critics checks the result.',
                style: Theme.of(context).textTheme.bodyLarge?.copyWith(
                      color: AppColors.muted,
                    ),
              ),
            ),
            SizedBox(height: phone ? 18 : 26),
            if (wide)
              Row(
                children: <Widget>[
                  loginButton,
                  const SizedBox(width: 12),
                  setupSlot,
                ],
              )
            else
              Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  loginButton,
                  const SizedBox(height: 12),
                  setupSlot,
                ],
              ),
          ],
        );
      },
    );
  }
}

class _PanelStatusChip extends StatelessWidget {
  const _PanelStatusChip();

  @override
  Widget build(BuildContext context) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 13, vertical: 9),
      decoration: BoxDecoration(
        color: AppColors.accent2Soft,
        border: Border.all(
          color: AppColors.accent2,
          width: AppGeometry.controlBorderWidth,
        ),
        borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
      ),
      child: const Text(
        'PANEL // ONLINE',
        style: TextStyle(
          color: AppColors.accent2Text,
          fontSize: 12,
          fontWeight: FontWeight.w900,
          letterSpacing: 2.2,
        ),
      ),
    );
  }
}

class _LandingFooter extends StatelessWidget {
  const _LandingFooter();

  @override
  Widget build(BuildContext context) {
    return const Row(
      children: <Widget>[
        BrandMark(size: 30),
        SizedBox(width: 10),
        Expanded(
          child: Text(
            'Cortex Critic Workbench',
            style: TextStyle(color: AppColors.muted, fontSize: 13),
          ),
        ),
        Text(
          'critic.alphaflux.net',
          style: TextStyle(color: AppColors.muted, fontSize: 12),
        ),
      ],
    );
  }
}
