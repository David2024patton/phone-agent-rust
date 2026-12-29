// Browser pre-scan API surface (TODO T-I.15). Mirrors
// queue_api.dart: platform-independent models plus a client
// whose real implementation loads only in the browser; the
// stub keeps non-web builds and tests compiling without the
// wasm host in the graph.

export 'prescan_models.dart';
export 'prescan_client_stub.dart'
    if (dart.library.html) 'prescan_client_web.dart';
