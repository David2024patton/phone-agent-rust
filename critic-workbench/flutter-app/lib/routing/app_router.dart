// The Router bridge for the location model: the framework's own
// Router owns the URL, and this parser and delegate translate
// between the browser's route information and AppRoute values.
//
// The Router API is load bearing here, not decorative. A plain
// MaterialApp(home:) app that mirrors its place to the hash by
// hand fights the framework's built-in route handling, which
// absorbs the last written fragment as its current location and
// restores the URL to it whenever the hash changes externally
// (proven live 2026-10-30 with an instrumented build: an external
// change to #/app/runs was pushed back to #/app/dashboard by the
// framework, and a hand-rolled echo guard could not reliably win
// the listener race). With the Router in charge, external changes
// arrive through setNewRoutePath and app navigation leaves through
// currentConfiguration, so there is exactly one writer and no
// fight.
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import 'app_route.dart';

/// Translates between route information and [AppRoute]. Under the
/// hash URL strategy the route lives in the URL fragment; the
/// parser accepts the fragment first and falls back to the path,
/// and restore hands the strategy the route's path form, which it
/// places back into the fragment.
class AppRouteParser extends RouteInformationParser<AppRoute> {
  const AppRouteParser();

  @override
  Future<AppRoute> parseRouteInformation(RouteInformation information) {
    final Uri uri = information.uri;
    final String raw = uri.fragment.isNotEmpty ? uri.fragment : uri.path;
    return SynchronousFuture<AppRoute>(AppRoute.parse(raw));
  }

  @override
  RouteInformation restoreRouteInformation(AppRoute configuration) {
    return RouteInformation(uri: Uri.parse(configuration.fragment.substring(1)));
  }
}

/// Holds the app's current route for the Router. App-originated
/// navigation calls [go]; browser-originated changes (deep link,
/// back, forward, a hand-edited hash) arrive through
/// [setNewRoutePath], which hands the route to the app state's
/// guard logic, and that logic calls [go] back synchronously with
/// the route the user actually lands on (a signed-out deep link
/// resolves to login, for example), so by the time the framework
/// reads [currentConfiguration] it holds the final route.
class AppRouterDelegate extends RouterDelegate<AppRoute>
    with ChangeNotifier, PopNavigatorRouterDelegateMixin<AppRoute> {
  AppRouterDelegate({
    required AppRoute initialRoute,
    required this.onExternalRoute,
    required this.screenBuilder,
  }) : _current = initialRoute;

  /// The app state's guard for browser-originated routes.
  final void Function(AppRoute route) onExternalRoute;

  /// Builds the screen for a route from the app state's fields.
  final Widget Function(AppRoute route) screenBuilder;

  @override
  final GlobalKey<NavigatorState> navigatorKey = GlobalKey<NavigatorState>();

  AppRoute _current;

  @override
  AppRoute get currentConfiguration => _current;

  /// Moves the app to [route] and tells the Router, which writes
  /// the matching hash. Called by the app state for every
  /// app-originated navigation and by the guard path for
  /// browser-originated ones.
  void go(AppRoute route) {
    if (route == _current) {
      return;
    }
    _current = route;
    notifyListeners();
  }

  /// Rebuilds the current screen without moving, for app state
  /// changes that are not navigation (a profile arriving, the
  /// setup flag flipping).
  void refresh() {
    notifyListeners();
  }

  @override
  Future<void> setNewRoutePath(AppRoute configuration) {
    if (configuration == _current) {
      return SynchronousFuture<void>(null);
    }
    onExternalRoute(configuration);
    return SynchronousFuture<void>(null);
  }

  @override
  Widget build(BuildContext context) {
    // One page per screen family. Every app route shares the 'app'
    // page key on purpose: the workbench shell must stay mounted
    // across section and run changes so its screens keep their
    // state (a half-typed run source survives a refresh-driven
    // section restore), and the route's section and run id reach
    // it as widget parameters it already knows how to adopt.
    final String pageKey =
        _current.isApp ? 'app' : _current.kind.name;
    return Navigator(
      key: navigatorKey,
      pages: <Page<void>>[
        MaterialPage<void>(
          key: ValueKey<String>(pageKey),
          child: screenBuilder(_current),
        ),
      ],
      onDidRemovePage: (Page<dynamic> page) {},
    );
  }
}
