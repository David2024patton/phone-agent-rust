import 'package:flutter/material.dart';

import '../../api/api_client.dart';
import '../../api/models.dart';
import '../../cortex_panel_status.dart';
import '../../cortex_search.dart';
import '../../pack_stage_api.dart';
import '../../queue_api.dart';
import '../../routing/app_route.dart';
import '../../runs_api.dart';
import '../../upload_api.dart';
import '../../theme/app_theme.dart';
import '../../widgets/app_card.dart';
import '../../widgets/app_input.dart';
import '../../widgets/app_popup.dart';
import '../../widgets/brand_mark.dart';
import '../../widgets/status_chip.dart';
import 'cortex_screen.dart';
import 'dashboard_screen.dart';
import 'keys_screen.dart';
import 'pack_stage_screen.dart';
import 'prescan_screen.dart';
import 'queue_screen.dart';
import 'runs_screen.dart';
import 'upload_screen.dart';

// The signed-in shell, rebuilt on the window law (Critic 6,
// record 45): the tile index is the base and it never leaves.
// Every section opens over it as a layer, a window with its own
// header and close control, and closing the layer returns to the
// index exactly as it was. There are no tabs, no sidebar, and no
// bottom navigation bar at any width. A layer stays mounted
// (offstage) after its first open, so a section's state survives
// closing and reopening its window, the way the old tab stack
// kept it.
class WorkbenchShell extends StatefulWidget {
  const WorkbenchShell({
    super.key,
    required this.apiClient,
    required this.profile,
    required this.onLogout,
    this.initialSection,
    this.initialRunId,
    this.onSectionOpened,
    this.onSectionClosed,
    this.onRunOpened,
    this.onRunClosed,
  });

  final ApiClient apiClient;
  final UserProfile profile;
  final VoidCallback onLogout;

  // Location restore, supplied by the app from the URL hash. The
  // shell opens with this section's layer up, and this run open
  // inside it, so a refresh returns to the same view. All
  // optional: without them the shell shows the plain index.
  final AppTab? initialSection;
  final String? initialRunId;

  // Location reports, so the app can keep the URL hash in step
  // with where the user actually is.
  final ValueChanged<AppTab>? onSectionOpened;
  final VoidCallback? onSectionClosed;
  final ValueChanged<String>? onRunOpened;
  final VoidCallback? onRunClosed;

  @override
  State<WorkbenchShell> createState() => _WorkbenchShellState();
}

class _WorkbenchShellState extends State<WorkbenchShell> {
  // The section whose layer is up, or null when the index itself
  // is what the user sees.
  AppTab? _openSection;

  // Sections opened at least once. Their layers stay mounted
  // offstage so their screens keep state across closes.
  final Set<AppTab> _openedSections = <AppTab>{};

  // A run picked from the Search sheet, handed to the Runs
  // screen as its restore id so the screen opens that run's
  // detail layer. A hash change naming a run clears it: the
  // hash is the address of record and wins over a stale pick.
  String? _searchRunId;

  @override
  void initState() {
    super.initState();
    final AppTab? initial = widget.initialSection;
    if (initial != null) {
      _openSection = initial;
      _openedSections.add(initial);
    }
  }

  @override
  void didUpdateWidget(WorkbenchShell oldWidget) {
    super.didUpdateWidget(oldWidget);
    if (widget.initialRunId != oldWidget.initialRunId) {
      _searchRunId = null;
    }
    // The app follows external hash changes (back, forward, an
    // edited hash) by rebuilding with a new initial section; adopt
    // it when it names a different place than the shell is
    // showing.
    if (widget.initialSection != oldWidget.initialSection &&
        widget.initialSection != _openSection) {
      final AppTab? section = widget.initialSection;
      setState(() {
        _openSection = section;
        if (section != null) {
          _openedSections.add(section);
        }
      });
    }
  }

  // Section clients built once over the shell's shared token
  // store, so every section authenticates through the one
  // signed-in session instead of each screen building its client
  // over a fresh TokenStore that rehydrates the same session.
  late final RunsApiClient _runsApiClient =
      RunsApiClient(tokenStore: widget.apiClient.tokenStore);
  late final QueueApiClient _queueApiClient =
      QueueApiClient(tokenStore: widget.apiClient.tokenStore);
  late final UploadApi _uploadApi = UploadApi(widget.apiClient.tokenStore);
  late final CortexApi _cortexApi = CortexApi(widget.apiClient.tokenStore);
  late final DashboardApi _dashboardApi =
      DashboardApi(tokenStore: widget.apiClient.tokenStore);
  late final PackStageApi _packStageApi =
      PackStageApi(tokenStore: widget.apiClient.tokenStore);

  void _open(AppTab tab) {
    if (tab == _openSection) {
      return;
    }
    setState(() {
      _openedSections.add(tab);
      _openSection = tab;
    });
    widget.onSectionOpened?.call(tab);
  }

  void _closeLayer() {
    if (_openSection == null) {
      return;
    }
    setState(() => _openSection = null);
    widget.onSectionClosed?.call();
  }

  Widget _screenFor(AppTab tab) {
    switch (tab) {
      case AppTab.dashboard:
        return DashboardScreen(
          dashboardApi: _dashboardApi,
          profile: widget.profile,
        );
      case AppTab.runs:
        return RunsScreen(
          apiClient: _runsApiClient,
          initialRunId: _searchRunId ?? widget.initialRunId,
          onRunOpened: widget.onRunOpened,
          onRunClosed: widget.onRunClosed,
        );
      case AppTab.upload:
        return UploadScreen(uploadApi: _uploadApi);
      case AppTab.keys:
        return KeysScreen(apiClient: widget.apiClient);
      case AppTab.cortex:
        return CortexScreen(cortexApi: _cortexApi);
      case AppTab.queue:
        return QueueScreen(
          apiClient: _queueApiClient,
          runsApiClient: _runsApiClient,
        );
      case AppTab.prescan:
        return const PrescanScreen();
      case AppTab.packstage:
        return PackStageScreen(
          api: _packStageApi,
          profile: widget.profile,
        );
    }
  }

  // Opens the Runs layer with one run's detail up, for a run
  // picked in the Search sheet. The Runs screen receives the id
  // as its restore id and opens the detail the same way it does
  // for a hash restore.
  void _openRunFromSearch(String runId) {
    setState(() {
      _searchRunId = runId;
      _openedSections.add(AppTab.runs);
      _openSection = AppTab.runs;
    });
    widget.onSectionOpened?.call(AppTab.runs);
  }

  // The Search sheet, in the shared popup: a real text field
  // that filters the sections as you type and, on submit,
  // searches the runs and Cortex for real (Critic 6 record 52).
  // Picking a section closes the sheet and opens that section's
  // layer; picking a run opens the Runs layer with that run's
  // detail up.
  void _openSearchSheet(BuildContext context) {
    // The Pack Stage is an operator section: its tile and its
    // search row show only for the roles its doors answer.
    final List<_Section> visible = packStageIsPrivileged(widget.profile.role)
        ? _sections
        : _sections
            .where((_Section section) => section.tab != AppTab.packstage)
            .toList(growable: false);
    showAppPopup<void>(
      context,
      child: _SearchSheet(
        sections: visible,
        openSection: _openSection,
        runsApiClient: _runsApiClient,
        cortexApi: _cortexApi,
        onOpenSection: (AppTab tab) {
          Navigator.of(context).pop();
          _open(tab);
        },
        onOpenRun: (String runId) {
          Navigator.of(context).pop();
          _openRunFromSearch(runId);
        },
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      body: SafeArea(
        child: Stack(
          children: <Widget>[
            Column(
              children: <Widget>[
                _ShellHeader(
                  profile: widget.profile,
                  onLogout: widget.onLogout,
                  onSearch: () => _openSearchSheet(context),
                  panelChip: PanelStatusChip(
                    tokenStore: widget.apiClient.tokenStore,
                  ),
                ),
                Expanded(
                  child: _WorkbenchIndex(
                    profile: widget.profile,
                    onOpen: _open,
                  ),
                ),
              ],
            ),
            for (final AppTab tab in _openedSections)
              Positioned.fill(
                key: ValueKey<AppTab>(tab),
                child: Offstage(
                  offstage: tab != _openSection,
                  child: TickerMode(
                    enabled: tab == _openSection,
                    child: IgnorePointer(
                      ignoring: tab != _openSection,
                      child: _SectionLayer(
                        section: _sectionFor(tab),
                        onClose: _closeLayer,
                        child: _screenFor(tab),
                      ),
                    ),
                  ),
                ),
              ),
          ],
        ),
      ),
    );
  }
}

// One workbench section: its identity on the index, in the layer
// header, and in search. The poster art is the landing's own art
// set, so the signed-in index wears the same pictures as the
// public page.
class _Section {
  const _Section({
    required this.tab,
    required this.label,
    required this.blurb,
    required this.icon,
    required this.selectedIcon,
    required this.image,
  });

  final AppTab tab;
  final String label;
  final String blurb;
  final IconData icon;
  final IconData selectedIcon;
  final String image;
}

const List<_Section> _sections = <_Section>[
  _Section(
    tab: AppTab.dashboard,
    label: 'Dashboard',
    blurb: 'Your profile, websites, and account history.',
    icon: Icons.dashboard_outlined,
    selectedIcon: Icons.dashboard,
    image: 'assets/images/hero-panel.jpg',
  ),
  _Section(
    tab: AppTab.runs,
    label: 'Runs',
    blurb: 'Start a panel run and read its findings.',
    icon: Icons.fact_check_outlined,
    selectedIcon: Icons.fact_check,
    image: 'assets/images/flow-panel.jpg',
  ),
  _Section(
    tab: AppTab.upload,
    label: 'Cortex Upload',
    blurb: 'File knowledge into Cortex.',
    icon: Icons.cloud_upload_outlined,
    selectedIcon: Icons.cloud_upload,
    image: 'assets/images/flow-ingest.jpg',
  ),
  _Section(
    tab: AppTab.keys,
    label: 'Keys',
    blurb: 'Mint and revoke your API keys.',
    icon: Icons.vpn_key_outlined,
    selectedIcon: Icons.vpn_key,
    image: 'assets/images/trust-passport.jpg',
  ),
  _Section(
    tab: AppTab.cortex,
    label: 'Cortex',
    blurb: 'Search what Cortex knows.',
    icon: Icons.hub_outlined,
    selectedIcon: Icons.hub,
    image: 'assets/images/trust-critics.jpg',
  ),
  _Section(
    tab: AppTab.queue,
    label: 'Queue',
    blurb: 'Runs waiting for a verdict, oldest first.',
    icon: Icons.rate_review_outlined,
    selectedIcon: Icons.rate_review,
    image: 'assets/images/flow-consensus.jpg',
  ),
  _Section(
    tab: AppTab.prescan,
    label: 'Pre-scan',
    blurb: 'Scan pasted content locally. Nothing is sent.',
    icon: Icons.radar_outlined,
    selectedIcon: Icons.radar,
    image: 'assets/images/flow-gate.jpg',
  ),
  _packStageSection,
];

// The Pack Stage section: the operator's view of the pack-fed
// pipeline. Its doors are admin-only, so the tile shows only
// for owner and admin session roles; the entry stays in the
// full section list so a restored route still gets its layer
// header, and the screen itself refuses plainly for any other
// role.
const _Section _packStageSection = _Section(
  tab: AppTab.packstage,
  label: 'Pack Stage',
  blurb: 'Judge fits, calibrations, and the pipeline state.',
  icon: Icons.inventory_2_outlined,
  selectedIcon: Icons.inventory_2,
  image: 'assets/images/flow-flatten.jpg',
);

_Section _sectionFor(AppTab tab) {
  return _sections.firstWhere((_Section section) => section.tab == tab);
}

// The index's two tile rows, in presentation order: the work
// first, then the account and data sections. The Inspect row
// is built here; the account row is the const list after it.
// The Pack Stage tile joins the Inspect row for owner and
// admin session roles only (its doors are admin-only); the
// row slides sideways, so a fourth tile costs no height.
List<_Section> _inspectSections(bool privileged) {
  return <_Section>[
    const _Section(
      tab: AppTab.runs,
      label: 'Runs',
      blurb: 'Start a panel run and read its findings.',
      icon: Icons.fact_check_outlined,
      selectedIcon: Icons.fact_check,
      image: 'assets/images/flow-panel.jpg',
    ),
    const _Section(
      tab: AppTab.queue,
      label: 'Queue',
      blurb: 'Runs waiting for a verdict, oldest first.',
      icon: Icons.rate_review_outlined,
      selectedIcon: Icons.rate_review,
      image: 'assets/images/flow-consensus.jpg',
    ),
    const _Section(
      tab: AppTab.prescan,
      label: 'Pre-scan',
      blurb: 'Scan pasted content locally. Nothing is sent.',
      icon: Icons.radar_outlined,
      selectedIcon: Icons.radar,
      image: 'assets/images/flow-gate.jpg',
    ),
    if (privileged) _packStageSection,
  ];
}

const List<_Section> _accountRow = <_Section>[
  _Section(
    tab: AppTab.dashboard,
    label: 'Dashboard',
    blurb: 'Your profile, websites, and account history.',
    icon: Icons.dashboard_outlined,
    selectedIcon: Icons.dashboard,
    image: 'assets/images/hero-panel.jpg',
  ),
  _Section(
    tab: AppTab.keys,
    label: 'Keys',
    blurb: 'Mint and revoke your API keys.',
    icon: Icons.vpn_key_outlined,
    selectedIcon: Icons.vpn_key,
    image: 'assets/images/trust-passport.jpg',
  ),
  _Section(
    tab: AppTab.upload,
    label: 'Cortex Upload',
    blurb: 'File knowledge into Cortex.',
    icon: Icons.cloud_upload_outlined,
    selectedIcon: Icons.cloud_upload,
    image: 'assets/images/flow-ingest.jpg',
  ),
  _Section(
    tab: AppTab.cortex,
    label: 'Cortex',
    blurb: 'Search what Cortex knows.',
    icon: Icons.hub_outlined,
    selectedIcon: Icons.hub,
    image: 'assets/images/trust-critics.jpg',
  ),
];

// The tile index itself: one hero card and two named rows of
// picture tiles sliding sideways, fitted to the one screen it is
// given. The index never scrolls down; the rows slide sideways,
// and the tile height gives up room first when the screen is
// short.
class _WorkbenchIndex extends StatelessWidget {
  const _WorkbenchIndex({required this.profile, required this.onOpen});

  final UserProfile profile;
  final ValueChanged<AppTab> onOpen;

  @override
  Widget build(BuildContext context) {
    final bool phone = MediaQuery.sizeOf(context).width < 700;
    return LayoutBuilder(
      builder: (BuildContext context, BoxConstraints constraints) {
        // Budget: hero about 118, two row titles with gaps about
        // 96, spacing 36. What is left splits between the two tile
        // rows, clamped so a tall screen keeps the landing's tile
        // proportions and a short one still fits whole.
        final double tileHeight =
            ((constraints.maxHeight - 250) / 2).clamp(128.0, 190.0);
        return Padding(
          padding: EdgeInsets.fromLTRB(
            phone ? 14 : 20,
            phone ? 14 : 18,
            phone ? 14 : 20,
            phone ? 14 : 18,
          ),
          child: Center(
            child: ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 1160),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  AppCard(
                    hero: true,
                    padding: EdgeInsets.all(phone ? 16 : 20),
                    child: Row(
                      children: <Widget>[
                        const BrandMark(size: 46),
                        const SizedBox(width: 14),
                        Expanded(
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            children: <Widget>[
                              Text(
                                'Pick a section. It opens over this page.',
                                style: Theme.of(context)
                                    .textTheme
                                    .titleLarge
                                    ?.copyWith(fontWeight: FontWeight.w900),
                              ),
                              const SizedBox(height: 5),
                              const Text(
                                'This index never leaves. A section opens as a window on top of it, and closing the window brings you back here.',
                                style: TextStyle(
                                  color: AppColors.muted,
                                  fontSize: 13,
                                  height: 1.4,
                                ),
                              ),
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                  SizedBox(height: phone ? 16 : 20),
                  _SectionRow(
                    title: 'Inspect',
                    sections: _inspectSections(
                      packStageIsPrivileged(profile.role),
                    ),
                    tileHeight: tileHeight,
                    onOpen: onOpen,
                  ),
                  SizedBox(height: phone ? 14 : 18),
                  _SectionRow(
                    title: 'Account and data',
                    sections: _accountRow,
                    tileHeight: tileHeight,
                    onOpen: onOpen,
                  ),
                ],
              ),
            ),
          ),
        );
      },
    );
  }
}

// One named row of section tiles sliding sideways, in the
// landing's arrangement: the row title on the left, round arrow
// buttons on the right, tiles underneath.
class _SectionRow extends StatefulWidget {
  const _SectionRow({
    required this.title,
    required this.sections,
    required this.tileHeight,
    required this.onOpen,
  });

  final String title;
  final List<_Section> sections;
  final double tileHeight;
  final ValueChanged<AppTab> onOpen;

  @override
  State<_SectionRow> createState() => _SectionRowState();
}

class _SectionRowState extends State<_SectionRow> {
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
                    ?.copyWith(fontSize: phone ? 20 : 24),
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
        const SizedBox(height: 10),
        SizedBox(
          height: widget.tileHeight,
          child: ListView.separated(
            controller: _controller,
            scrollDirection: Axis.horizontal,
            // Room on the right and bottom so the last tile's hard
            // shadow is not clipped by the list viewport.
            padding: const EdgeInsets.only(right: 10, bottom: 10),
            itemCount: widget.sections.length,
            separatorBuilder: (BuildContext context, int index) =>
                const SizedBox(width: 14),
            itemBuilder: (BuildContext context, int index) => _SectionTile(
              section: widget.sections[index],
              height: widget.tileHeight - 10,
              onTap: () => widget.onOpen(widget.sections[index].tab),
            ),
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
    final bool phone = MediaQuery.sizeOf(context).width < 700;
    return Tooltip(
      message: tooltip,
      child: GestureDetector(
        onTap: onTap,
        child: Container(
          width: phone ? 40 : 46,
          height: phone ? 40 : 46,
          decoration: BoxDecoration(
            color: AppColors.surfaceRaised,
            shape: BoxShape.circle,
            border: Border.all(
              color: AppColors.borderStrong,
              width: AppGeometry.controlBorderWidth,
            ),
            boxShadow: const <BoxShadow>[AppGeometry.hardShadowSmall],
          ),
          child: Icon(icon, color: AppColors.text, size: phone ? 22 : 26),
        ),
      ),
    );
  }
}

// One picture tile on the index: poster band on top, the
// section's icon and name under it, one short line of what the
// section is for. A tap opens the section's layer.
class _SectionTile extends StatelessWidget {
  const _SectionTile({
    required this.section,
    required this.height,
    required this.onTap,
  });

  final _Section section;
  final double height;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final bool phone = MediaQuery.sizeOf(context).width < 700;
    final double bandHeight = (height * 0.46).clamp(48.0, 84.0);
    return SizedBox(
      width: phone ? 188 : 232,
      height: height,
      child: Material(
        color: Colors.transparent,
        child: InkWell(
          onTap: onTap,
          borderRadius: BorderRadius.circular(AppGeometry.cardRadius),
          child: AppCard(
            padding: const EdgeInsets.all(12),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                ClipRRect(
                  borderRadius: BorderRadius.circular(14),
                  child: Image.asset(
                    section.image,
                    width: double.infinity,
                    height: bandHeight,
                    fit: BoxFit.cover,
                  ),
                ),
                const SizedBox(height: 10),
                Row(
                  children: <Widget>[
                    Icon(section.icon, color: AppColors.accent, size: 20),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Text(
                        section.label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: const TextStyle(
                          color: AppColors.text,
                          fontSize: 15,
                          fontWeight: FontWeight.w800,
                        ),
                      ),
                    ),
                  ],
                ),
                const SizedBox(height: 4),
                Text(
                  section.blurb,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: const TextStyle(
                    color: AppColors.muted,
                    fontSize: 12,
                    height: 1.35,
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    );
  }
}

// A section's window: a bordered card surface floating over the
// index with its own header (the section's icon and name, and the
// close control). Closing it is the only way out, per the window
// law. On a phone the window takes the whole screen; on anything
// wider it floats inset, so the index stays visible at the edges
// and the layer reads as a layer.
class _SectionLayer extends StatelessWidget {
  const _SectionLayer({
    required this.section,
    required this.onClose,
    required this.child,
  });

  final _Section section;
  final VoidCallback onClose;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final bool phone = MediaQuery.sizeOf(context).width < 700;
    final BorderRadius radius = BorderRadius.circular(
      phone ? 0 : AppGeometry.cardRadius,
    );
    return Padding(
      padding: EdgeInsets.all(phone ? 0 : 18),
      child: DecoratedBox(
        decoration: BoxDecoration(
          color: AppColors.background,
          borderRadius: radius,
          border: Border.all(
            color: AppColors.borderStrong,
            width: AppGeometry.cardBorderWidth,
          ),
          boxShadow: phone ? null : const <BoxShadow>[AppGeometry.hardShadow],
        ),
        child: ClipRRect(
          borderRadius: radius,
          child: Column(
            children: <Widget>[
              Container(
                constraints: const BoxConstraints(minHeight: 60),
                padding:
                    const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
                decoration: const BoxDecoration(
                  color: AppColors.background,
                  border: Border(
                    bottom: BorderSide(
                      color: AppColors.border,
                      width: AppGeometry.cardBorderWidth,
                    ),
                  ),
                ),
                child: Row(
                  children: <Widget>[
                    const SizedBox(width: 6),
                    Icon(section.selectedIcon,
                        color: AppColors.accent, size: 22),
                    const SizedBox(width: 10),
                    Expanded(
                      child: Text(
                        section.label,
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: Theme.of(context)
                            .textTheme
                            .titleLarge
                            ?.copyWith(fontWeight: FontWeight.w900),
                      ),
                    ),
                    IconButton(
                      onPressed: onClose,
                      tooltip: 'Close ${section.label}',
                      icon: const Icon(Icons.close),
                    ),
                  ],
                ),
              ),
              Expanded(child: child),
            ],
          ),
        ),
      ),
    );
  }
}

// The shell header over the index: brand on the left, the panel
// chip and the signed-in identity on wide screens, and the search
// and logout actions. It names the index, never a section: a
// section's own name rides in its layer's header.
class _ShellHeader extends StatelessWidget {
  const _ShellHeader({
    required this.profile,
    required this.onLogout,
    required this.onSearch,
    this.panelChip,
  });

  final UserProfile profile;
  final VoidCallback onLogout;
  final VoidCallback onSearch;
  final Widget? panelChip;

  @override
  Widget build(BuildContext context) {
    final bool compact = MediaQuery.sizeOf(context).width < 720;
    return Container(
      constraints: BoxConstraints(minHeight: compact ? 62 : 72),
      padding: EdgeInsets.symmetric(
        horizontal: compact ? 16 : 24,
        vertical: compact ? 8 : 12,
      ),
      decoration: const BoxDecoration(
        color: AppColors.background,
        border: Border(
          bottom: BorderSide(
            color: AppColors.border,
            width: AppGeometry.cardBorderWidth,
          ),
        ),
      ),
      child: Row(
        children: <Widget>[
          const BrandMark(size: 38),
          const SizedBox(width: 11),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              mainAxisAlignment: MainAxisAlignment.center,
              children: <Widget>[
                Text(
                  'Cortex Critic Workbench',
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: Theme.of(context)
                      .textTheme
                      .titleLarge
                      ?.copyWith(fontWeight: FontWeight.w900),
                ),
                if (!compact)
                  const Text(
                    'Tile index',
                    style: TextStyle(color: AppColors.muted, fontSize: 12),
                  ),
                if (compact && panelChip != null) ...<Widget>[
                  const SizedBox(height: 5),
                  panelChip!,
                ],
              ],
            ),
          ),
          const SizedBox(width: 12),
          if (!compact && panelChip != null) ...<Widget>[
            panelChip!,
            const SizedBox(width: 12),
          ],
          if (!compact) ...<Widget>[
            _HeaderIdentity(profile: profile),
            const SizedBox(width: 8),
          ] else
            StatusChip(
              label: profile.owner.isEmpty ? 'Owner' : profile.owner,
              color: AppColors.muted,
              backgroundColor: AppColors.surfaceRaised,
            ),
          IconButton(
            onPressed: onSearch,
            tooltip: 'Search',
            icon: const Icon(Icons.search),
          ),
          IconButton(
            onPressed: onLogout,
            tooltip: 'Log out',
            icon: const Icon(Icons.logout),
          ),
        ],
      ),
    );
  }
}

class _HeaderIdentity extends StatelessWidget {
  const _HeaderIdentity({required this.profile});

  final UserProfile profile;

  @override
  Widget build(BuildContext context) {
    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        _Avatar(email: profile.email),
        const SizedBox(width: 10),
        Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          mainAxisAlignment: MainAxisAlignment.center,
          children: <Widget>[
            ConstrainedBox(
              constraints: const BoxConstraints(maxWidth: 240),
              child: Text(
                profile.email,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: const TextStyle(
                  color: AppColors.text,
                  fontSize: 13,
                  fontWeight: FontWeight.w700,
                ),
              ),
            ),
            const SizedBox(height: 3),
            StatusChip(
              label: profile.owner.isEmpty
                  ? 'Owner scoped'
                  : 'Owner: ${profile.owner}',
              color: AppColors.muted,
              backgroundColor: AppColors.surfaceRaised,
            ),
          ],
        ),
      ],
    );
  }
}

class _Avatar extends StatelessWidget {
  const _Avatar({required this.email});

  final String email;

  @override
  Widget build(BuildContext context) {
    final String initial =
        email.isEmpty ? '?' : email.substring(0, 1).toUpperCase();
    return Container(
      width: 38,
      height: 38,
      alignment: Alignment.center,
      decoration: BoxDecoration(
        color: AppColors.accentSoft,
        shape: BoxShape.circle,
        border: Border.all(color: AppColors.borderStrong, width: 2),
        boxShadow: const <BoxShadow>[AppGeometry.hardShadowSmall],
      ),
      child: Text(
        initial,
        style: const TextStyle(
          color: AppColors.text,
          fontSize: 14,
          fontWeight: FontWeight.w700,
        ),
      ),
    );
  }
}

// The Search sheet's content (Critic 6 record 52): the text
// field filters the section rows live as the user types, and
// submitting runs a real search over two sources: the account's
// runs (the run list, matched client side on source, type,
// status, and id) and Cortex knowledge (the same search door
// the Cortex screen uses). A failed source reports through the
// error popup; whatever the other source found still shows.
class _SearchSheet extends StatefulWidget {
  const _SearchSheet({
    required this.sections,
    required this.openSection,
    required this.runsApiClient,
    required this.cortexApi,
    required this.onOpenSection,
    required this.onOpenRun,
  });

  final List<_Section> sections;
  final AppTab? openSection;
  final RunsApiClient runsApiClient;
  final CortexApi cortexApi;
  final ValueChanged<AppTab> onOpenSection;
  final ValueChanged<String> onOpenRun;

  @override
  State<_SearchSheet> createState() => _SearchSheetState();
}

class _SearchSheetState extends State<_SearchSheet> {
  final TextEditingController _controller = TextEditingController();
  String _query = '';
  bool _searching = false;
  bool _searched = false;
  List<RunRecord> _runResults = const <RunRecord>[];
  List<CortexChunk> _cortexResults = const <CortexChunk>[];

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  Future<void> _search() async {
    final String query = _controller.text.trim();
    if (query.isEmpty || _searching) {
      return;
    }
    setState(() => _searching = true);
    final String needle = query.toLowerCase();
    String? failure;
    List<RunRecord> runs = const <RunRecord>[];
    try {
      final List<RunRecord> all = await widget.runsApiClient.listRuns();
      runs = all
          .where(
            (RunRecord run) =>
                run.source.toLowerCase().contains(needle) ||
                run.sourceType.toLowerCase().contains(needle) ||
                run.status.toLowerCase().contains(needle) ||
                run.id.toLowerCase().contains(needle),
          )
          .take(8)
          .toList(growable: false);
    } catch (e) {
      failure = 'Runs could not be searched: $e';
    }
    List<CortexChunk> chunks = const <CortexChunk>[];
    try {
      chunks = (await widget.cortexApi.searchCortex(query))
          .take(8)
          .toList(growable: false);
    } catch (e) {
      failure ??= 'Cortex could not be searched: $e';
    }
    if (!mounted) {
      return;
    }
    setState(() {
      _searching = false;
      _searched = true;
      _runResults = runs;
      _cortexResults = chunks;
    });
    if (failure != null) {
      showErrorPopup(context, failure);
    }
  }

  @override
  Widget build(BuildContext context) {
    final String needle = _query.trim().toLowerCase();
    final List<_Section> visible = needle.isEmpty
        ? widget.sections
        : widget.sections
            .where(
              (_Section section) =>
                  section.label.toLowerCase().contains(needle) ||
                  section.blurb.toLowerCase().contains(needle),
            )
            .toList(growable: false);
    return AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Text('Search', style: Theme.of(context).textTheme.titleLarge),
          const SizedBox(height: 6),
          const Text(
            'Filter the sections by name, or search your runs and what Cortex knows.',
            style: TextStyle(color: AppColors.muted, fontSize: 13),
          ),
          const SizedBox(height: 14),
          TextField(
            controller: _controller,
            textInputAction: TextInputAction.search,
            style: const TextStyle(color: AppColors.text, fontSize: 16),
            decoration: AppInput.decoration(
              label: 'Search',
              hint: 'A section name, a run source, a topic',
              icon: Icons.search,
            ),
            onChanged: (String value) => setState(() => _query = value),
            onSubmitted: (_) => _search(),
          ),
          const SizedBox(height: 10),
          for (int i = 0; i < visible.length; i++) ...<Widget>[
            _SearchRow(
              section: visible[i],
              selected: widget.openSection == visible[i].tab,
              onTap: () => widget.onOpenSection(visible[i].tab),
            ),
            if (i != visible.length - 1) const Divider(height: 8),
          ],
          if (needle.isNotEmpty) ...<Widget>[
            const SizedBox(height: 14),
            ElevatedButton.icon(
              onPressed: _searching ? null : _search,
              icon: _searching
                  ? const SizedBox(
                      width: 18,
                      height: 18,
                      child: CircularProgressIndicator(strokeWidth: 2.2),
                    )
                  : const Icon(Icons.search, size: 19),
              label: Text(_searching ? 'Searching' : 'Search runs and Cortex'),
            ),
          ],
          if (_searched) ...<Widget>[
            const SizedBox(height: 18),
            const Text(
              'RUNS',
              style: TextStyle(
                color: AppColors.muted,
                fontSize: 11,
                fontWeight: FontWeight.w700,
                letterSpacing: 0.7,
              ),
            ),
            const SizedBox(height: 6),
            if (_runResults.isEmpty)
              const Text(
                'No runs match.',
                style: TextStyle(color: AppColors.muted, fontSize: 13.5),
              ),
            for (final RunRecord run in _runResults)
              _SearchResultRow(
                icon: Icons.fact_check_outlined,
                title: run.source.isEmpty ? run.id : run.source,
                subtitle: '${run.sourceType} | ${run.status}',
                onTap: () => widget.onOpenRun(run.id),
              ),
            const SizedBox(height: 14),
            const Text(
              'CORTEX',
              style: TextStyle(
                color: AppColors.muted,
                fontSize: 11,
                fontWeight: FontWeight.w700,
                letterSpacing: 0.7,
              ),
            ),
            const SizedBox(height: 6),
            if (_cortexResults.isEmpty)
              const Text(
                'Nothing in Cortex matches.',
                style: TextStyle(color: AppColors.muted, fontSize: 13.5),
              ),
            for (final CortexChunk chunk in _cortexResults)
              _SearchResultRow(
                icon: Icons.hub_outlined,
                title: chunk.source.isEmpty ? 'Cortex record' : chunk.source,
                subtitle: chunk.text,
                onTap: () => widget.onOpenSection(AppTab.cortex),
              ),
          ],
        ],
      ),
    );
  }
}

// One result row in the Search sheet: icon, a title, and a short
// subtitle, tapped to go to the thing it names.
class _SearchResultRow extends StatelessWidget {
  const _SearchResultRow({
    required this.icon,
    required this.title,
    required this.subtitle,
    required this.onTap,
  });

  final IconData icon;
  final String title;
  final String subtitle;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return InkWell(
      onTap: onTap,
      borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 10),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: <Widget>[
            Icon(icon, color: AppColors.muted, size: 20),
            const SizedBox(width: 12),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Text(
                    title,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: const TextStyle(
                      color: AppColors.text,
                      fontSize: 14,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                  if (subtitle.isNotEmpty) ...<Widget>[
                    const SizedBox(height: 2),
                    Text(
                      subtitle,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 12.5,
                        height: 1.4,
                      ),
                    ),
                  ],
                ],
              ),
            ),
            const Icon(
              Icons.chevron_right,
              size: 18,
              color: AppColors.faint,
            ),
          ],
        ),
      ),
    );
  }
}

// One row in the Search sheet: icon, the section's full name, and
// a marker for the section already open.
class _SearchRow extends StatelessWidget {
  const _SearchRow({
    required this.section,
    required this.selected,
    required this.onTap,
  });

  final _Section section;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    return InkWell(
      onTap: onTap,
      borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 12),
        child: Row(
          children: <Widget>[
            Icon(
              selected ? section.selectedIcon : section.icon,
              color: selected ? AppColors.text : AppColors.muted,
              size: 21,
            ),
            const SizedBox(width: 12),
            Expanded(
              child: Text(
                section.label,
                style: TextStyle(
                  color: selected ? AppColors.text : AppColors.muted,
                  fontSize: 14,
                  fontWeight: selected ? FontWeight.w900 : FontWeight.w800,
                ),
              ),
            ),
            Icon(
              selected ? Icons.check : Icons.chevron_right,
              size: 18,
              color: selected ? AppColors.accent : AppColors.faint,
            ),
          ],
        ),
      ),
    );
  }
}
