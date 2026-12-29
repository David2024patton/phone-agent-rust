import 'pack_stage_models.dart';

// Non-web stand-in for the pack stage client, mirroring
// runs_client_stub.dart: the real client talks to the
// server through the browser session store, which does not
// exist off the web. VM tests only need the type to exist
// (they exercise the models and widgets through fakes,
// never a live client), so every method here fails plainly
// if one is ever called off the web.
class PackStageApi {
  PackStageApi({dynamic tokenStore, dynamic httpClient})
      : tokenStore = tokenStore;

  /// Kept as a field (untyped off the web) so the screen's
  /// construction reads the same in both graphs.
  final dynamic tokenStore;

  Future<PackShelf> fetchShelf() {
    throw UnsupportedError('The pack stage client is available on the web.');
  }

  Future<PackCalibrationList> fetchCalibrations() {
    throw UnsupportedError('The pack stage client is available on the web.');
  }

  Future<PackPipelineState> fetchPackPipeline() {
    throw UnsupportedError('The pack stage client is available on the web.');
  }

  Future<SandboxStageState> fetchSandboxStage() {
    throw UnsupportedError('The pack stage client is available on the web.');
  }

  Future<PackBundleManifest> fetchBundle(String id) {
    throw UnsupportedError('The pack stage client is available on the web.');
  }
}
