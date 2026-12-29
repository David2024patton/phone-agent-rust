// Location model for the whole app: one value describes where the
// user is, and it serializes to and from the URL hash so a browser
// refresh restores the place instead of resetting to the start.
// This file stays free of browser imports so the parse and
// serialize round trips can be unit tested on any platform.

/// The workbench sections, in the order the shell's tile
/// index presents them. A section is not a tab: the index stays on
/// screen as the base and a section opens over it as a layer.
enum AppTab { dashboard, runs, upload, keys, cortex, queue, prescan, packstage }

/// URL path segment for a tab.
extension AppTabPath on AppTab {
  String get path {
    switch (this) {
      case AppTab.dashboard:
        return 'dashboard';
      case AppTab.runs:
        return 'runs';
      case AppTab.upload:
        return 'upload';
      case AppTab.keys:
        return 'keys';
      case AppTab.cortex:
        return 'cortex';
      case AppTab.queue:
        return 'queue';
      case AppTab.prescan:
        return 'prescan';
      case AppTab.packstage:
        return 'packstage';
    }
  }
}

/// Resolves a URL path segment to a tab, or null when it names none.
AppTab? appTabFromPath(String segment) {
  for (final AppTab tab in AppTab.values) {
    if (tab.path == segment) {
      return tab;
    }
  }
  return null;
}

enum AppRouteKind { landing, login, setup, app }

/// Where the user is. Public routes carry no payload; an app route
/// carries the section open as a layer over the tile index, and a
/// runs route may carry the open run's id so a refresh lands back
/// on that run's detail. The index route is an app route with no
/// section: the index itself, nothing open over it.
class AppRoute {
  const AppRoute._(this.kind, this.tab, this.runId);

  const AppRoute.landing() : this._(AppRouteKind.landing, null, null);

  const AppRoute.login() : this._(AppRouteKind.login, null, null);

  const AppRoute.setup() : this._(AppRouteKind.setup, null, null);

  const AppRoute.app(AppTab tab, {String? runId})
      : this._(AppRouteKind.app, tab, runId);

  const AppRoute.index() : this._(AppRouteKind.app, null, null);

  final AppRouteKind kind;

  /// The section open as a layer for an app route; null for public
  /// routes and for the index route.
  final AppTab? tab;

  /// The open run's id for a runs route; null everywhere else.
  final String? runId;

  bool get isApp => kind == AppRouteKind.app;

  /// The URL hash for this route, including the leading '#'.
  String get fragment {
    switch (kind) {
      case AppRouteKind.landing:
        return '#/';
      case AppRouteKind.login:
        return '#/login';
      case AppRouteKind.setup:
        return '#/setup';
      case AppRouteKind.app:
        if (tab == null) {
          return '#/app';
        }
        final StringBuffer buffer = StringBuffer('#/app/${tab!.path}');
        if (tab == AppTab.runs && runId != null && runId!.isNotEmpty) {
          buffer.write('/${Uri.encodeComponent(runId!)}');
        }
        return buffer.toString();
    }
  }

  /// Parses a URL hash (with or without the leading '#') into a
  /// route. Anything unrecognized resolves to the landing route, so
  /// a hand-edited or stale hash can never strand the app.
  static AppRoute parse(String raw) {
    String text = raw.trim();
    if (text.startsWith('#')) {
      text = text.substring(1);
    }
    final List<String> segments = text
        .split('/')
        .where((String segment) => segment.isNotEmpty)
        .map(_decodeSegment)
        .toList(growable: false);
    if (segments.isEmpty) {
      return const AppRoute.landing();
    }
    switch (segments.first) {
      case 'login':
        return const AppRoute.login();
      case 'setup':
        return const AppRoute.setup();
      case 'app':
        if (segments.length < 2) {
          return const AppRoute.index();
        }
        final AppTab? tab = appTabFromPath(segments[1]);
        if (tab == null) {
          return const AppRoute.index();
        }
        if (tab == AppTab.runs && segments.length >= 3) {
          return AppRoute.app(tab, runId: segments[2]);
        }
        return AppRoute.app(tab);
      default:
        return const AppRoute.landing();
    }
  }

  static String _decodeSegment(String segment) {
    try {
      return Uri.decodeComponent(segment);
    } on ArgumentError {
      return segment;
    } on FormatException {
      return segment;
    }
  }

  @override
  bool operator ==(Object other) {
    return other is AppRoute &&
        other.kind == kind &&
        other.tab == tab &&
        other.runId == runId;
  }

  @override
  int get hashCode => Object.hash(kind, tab, runId);

  @override
  String toString() => 'AppRoute($fragment)';
}
