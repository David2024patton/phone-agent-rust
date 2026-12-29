// Runs API: models and a small client for the /api/runs endpoints.
//
// This lives outside lib/api on purpose. The shared ApiClient is owned by
// the auth and keys work and has no run methods yet, so the Runs tab talks
// to the server through this client instead. It deliberately mirrors
// ApiClient: same Uri.base resolution, same Bearer header from TokenStore,
// same ApiException type and error wording, so behavior stays consistent
// across tabs. The workbench shell builds one of these over its shared
// token store and passes it into RunsScreen; used standalone, the screen
// falls back to building one over a fresh TokenStore, which rehydrates
// the same session from browser storage.

// The report download hands bytes to the browser, which only
// exists on the web; the web body lives behind this export so VM
// tests (and any other non-web target) can import the run models
// without dart:html.
export 'run_export_stub.dart'
    if (dart.library.html) 'run_export_web.dart';
export 'run_models.dart';
export 'runs_client_stub.dart'
    if (dart.library.html) 'runs_client.dart';

