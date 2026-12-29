// Pack stage API surface (Lane E). Mirrors runs_api.dart:
// platform-independent models plus a client whose real
// implementation loads only in the browser; the stub keeps
// non-web builds and tests compiling without a browser-only
// client in the graph.

export 'pack_stage_models.dart';
export 'pack_stage_client_stub.dart'
    if (dart.library.html) 'pack_stage_client.dart';
