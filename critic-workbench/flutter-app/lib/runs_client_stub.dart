import 'dart:typed_data';

import 'run_export_types.dart';
import 'run_models.dart';

// Non-web stand-in for the runs client: the real client talks to
// the server through the browser session store, which does not
// exist off the web. VM tests only need the type to exist (they
// exercise the models and widgets, never a live client), so every
// method here fails plainly if one is ever called off the web.
class RunsApiClient implements RunsExportClient {
  RunsApiClient({dynamic tokenStore, dynamic httpClient});

  bool get isOwnerOrAdmin => false;

  @override
  Future<List<int>> exportRun(String id, String format) {
    throw UnsupportedError('The runs client is available on the web.');
  }

  Future<List<RunRecord>> listRuns() {
    throw UnsupportedError('The runs client is available on the web.');
  }

  Future<RunRecord> createRun({
    required String sourceType,
    required String source,
    int? prNumber,
    String? baseRef,
    String? headRef,
    String? mode,
    String? depth,
  }) {
    throw UnsupportedError('The runs client is available on the web.');
  }

  Future<RunDetail> getRun(String id) {
    throw UnsupportedError('The runs client is available on the web.');
  }

  Future<RunLogsPayload> getRunLogs(String id) {
    throw UnsupportedError('The runs client is available on the web.');
  }

  Future<RunWalk> getScreenshots(String id) {
    throw UnsupportedError('The runs client is available on the web.');
  }

  Future<Uint8List> getScreenshot(String id, String name) {
    throw UnsupportedError('The runs client is available on the web.');
  }
}
