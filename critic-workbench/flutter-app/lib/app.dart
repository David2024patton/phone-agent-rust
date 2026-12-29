import 'dart:async';

import 'package:flutter/material.dart';

import 'api/api_client.dart';
import 'api/models.dart';
import 'api/token_store.dart';
import 'routing/app_route.dart';
import 'routing/app_router.dart';
import 'screens/auth/login_screen.dart';
import 'screens/auth/setup_screen.dart';
import 'screens/landing/landing_screen.dart';
import 'screens/workbench/workbench_shell.dart';
import 'theme/app_theme.dart';

// The app's place lives in an AppRoute carried by the framework
// Router (see routing/app_router.dart for why the Router owns the
// URL), so a browser refresh restores the section (and the open
// run) the user was on instead of resetting to the start. Session
// expiry arrives through the token store: the route the user was
// on is remembered, login is shown, and a successful login returns
// them to that route instead of the tile index.
class CriticWorkbenchApp extends StatefulWidget {
  const CriticWorkbenchApp({super.key});

  @override
  State<CriticWorkbenchApp> createState() => _CriticWorkbenchAppState();
}

class _CriticWorkbenchAppState extends State<CriticWorkbenchApp> {
  late final TokenStore _tokenStore;
  late final ApiClient _apiClient;
  late final AppRouterDelegate _router;
  StreamSubscription<void>? _expirySubscription;
  UserProfile? _profile;
  AppRoute? _intendedRoute;
  bool _setupOpen = false;
  String _loginEmail = '';

  AppRoute get _route => _router.currentConfiguration;

  bool get _signedIn => _tokenStore.hasToken && _profile != null;

  @override
  void initState() {
    super.initState();
    _tokenStore = TokenStore();
    _apiClient = ApiClient(_tokenStore);
    _expirySubscription =
        _tokenStore.sessionExpired.listen((_) => _handleSessionExpired());

    final AppRoute initial = AppRoute.parse(Uri.base.fragment);
    _profile = _tokenStore.profile;
    AppRoute start = initial;
    bool needsSetupCheck = false;
    if (_tokenStore.hasToken && _profile != null) {
      if (_tokenStore.isExpired) {
        // A stored session that is already expired takes the
        // expiry path at once: remember where the link pointed,
        // drop the dead session, and land on login. The expiry
        // notification fires too, but the handler sees the app
        // already signed out on a public route and leaves this
        // state alone.
        if (initial.isApp) {
          _intendedRoute = initial;
        }
        start = const AppRoute.login();
        _profile = null;
        _tokenStore.expireSession();
      } else if (!initial.isApp) {
        start = const AppRoute.index();
      }
    } else {
      _tokenStore.clear();
      _profile = null;
      if (initial.isApp) {
        // A deep link into the app with no session: hold the
        // destination and ask for login first.
        _intendedRoute = initial;
        start = const AppRoute.login();
      }
      needsSetupCheck = true;
    }
    _router = AppRouterDelegate(
      initialRoute: start,
      onExternalRoute: _applyExternalRoute,
      screenBuilder: _buildScreen,
    );
    if (needsSetupCheck) {
      _checkSetup();
    }
  }

  @override
  void dispose() {
    _expirySubscription?.cancel();
    _router.dispose();
    super.dispose();
  }

  Future<void> _checkSetup() async {
    try {
      final bool open = await _apiClient.setupStatus();
      if (mounted) {
        setState(() => _setupOpen = open);
        _router.refresh();
      }
    } catch (_) {
      if (mounted) {
        setState(() => _setupOpen = false);
        _router.refresh();
      }
    }
  }

  void _go(AppRoute route) {
    _router.go(route);
  }

  void _showLanding() {
    _go(const AppRoute.landing());
    _checkSetup();
  }

  void _showLogin([String email = '']) {
    setState(() => _loginEmail = email);
    _go(const AppRoute.login());
  }

  void _showSetup() {
    _go(const AppRoute.setup());
  }

  void _handleLogin(AuthSession session) {
    // Return to the remembered destination when there is one; the
    // tile index otherwise.
    final AppRoute destination = _intendedRoute ?? const AppRoute.index();
    setState(() {
      _profile = session.user;
      _setupOpen = false;
      _intendedRoute = null;
    });
    _go(destination);
  }

  void _handleLogout() {
    // Revoke the session server-side too, then clear the local
    // store: the ordering lives in ApiClient.signOut (logout
    // reads the live token before the store clears), and
    // clearing only this browser left a copied token valid
    // until expiry.
    _apiClient.signOut();
    setState(() {
      _profile = null;
      _intendedRoute = null;
      _loginEmail = '';
    });
    _go(const AppRoute.landing());
    _checkSetup();
  }

  // The shared token store reported the session over (an expired
  // stored expiry, or a 401 from any client). Drop to login and
  // remember the app route the user was on, if any.
  void _handleSessionExpired() {
    if (!mounted) {
      return;
    }
    if (_profile == null && !_route.isApp) {
      // Already signed out on a public route; nothing to drop, and
      // any remembered destination stays as it is.
      return;
    }
    if (_route.isApp) {
      _intendedRoute = _route;
    }
    setState(() => _profile = null);
    _go(const AppRoute.login());
  }

  // The URL changed outside the app's own navigation: a deep link
  // arriving, browser back or forward, or a hand-edited hash. The
  // Router hands the route here and this guard decides where the
  // user actually lands, under the same signed-in rules as
  // startup, calling back into the router with the final route.
  void _applyExternalRoute(AppRoute route) {
    if (!mounted) {
      return;
    }
    if (_signedIn) {
      // A signed-in user stays in the app; a public hash resolves
      // to the tile index rather than bouncing them to the
      // landing. Manual logout is the way out.
      _go(route.isApp ? route : const AppRoute.index());
      return;
    }
    if (route.isApp) {
      setState(() => _intendedRoute = route);
      _go(const AppRoute.login());
      return;
    }
    _go(route);
    if (route.kind == AppRouteKind.landing) {
      _checkSetup();
    }
  }

  void _handleSectionOpened(AppTab tab) {
    _go(AppRoute.app(tab));
  }

  void _handleSectionClosed() {
    _go(const AppRoute.index());
  }

  void _handleRunOpened(String runId) {
    _go(AppRoute.app(AppTab.runs, runId: runId));
  }

  void _handleRunClosed() {
    _go(const AppRoute.app(AppTab.runs));
  }

  Widget _buildScreen(AppRoute route) {
    final UserProfile? profile = _profile;
    if (_signedIn && profile != null) {
      return WorkbenchShell(
        apiClient: _apiClient,
        profile: profile,
        onLogout: _handleLogout,
        initialSection: route.tab,
        initialRunId: route.runId,
        onSectionOpened: _handleSectionOpened,
        onSectionClosed: _handleSectionClosed,
        onRunOpened: _handleRunOpened,
        onRunClosed: _handleRunClosed,
      );
    }
    if (route.kind == AppRouteKind.login) {
      return LoginScreen(
        authGateway: _apiClient,
        initialEmail: _loginEmail,
        setupOpen: _setupOpen,
        onBack: _showLanding,
        onSetup: _showSetup,
        onLogin: _handleLogin,
      );
    }
    if (route.kind == AppRouteKind.setup) {
      return SetupScreen(
        setupGateway: _apiClient,
        onBack: _showLanding,
        onContinueToLogin: _showLogin,
      );
    }
    return LandingScreen(
      setupOpen: _setupOpen,
      onLogin: () => _showLogin(),
      onSetup: _showSetup,
    );
  }

  @override
  Widget build(BuildContext context) {
    return MaterialApp.router(
      title: 'Cortex Critic Workbench',
      debugShowCheckedModeBanner: false,
      theme: AppTheme.dark(),
      routerDelegate: _router,
      routeInformationParser: const AppRouteParser(),
    );
  }
}
