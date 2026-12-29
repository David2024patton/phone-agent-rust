// The AppRefresher seam: pull-to-refresh update checks. The real
// implementation lives in app_refresher_web.dart and touches
// dart:html, which exists only on the web; the stub twin keeps the
// same surface as a no-op everywhere else, so screens and frames
// import this file unconditionally and non-web code (including VM
// widget tests) compiles against it.
export 'app_refresher_stub.dart'
    if (dart.library.html) 'app_refresher_web.dart';
