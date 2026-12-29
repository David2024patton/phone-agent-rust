import 'queue_models.dart';
import 'run_models.dart';

// Non-web stand-in for the queue client, mirroring
// runs_client_stub.dart: the real client talks to the
// server through the browser session store, which does not
// exist off the web. VM tests only need the type to exist
// (they exercise the models and widgets, never a live
// client), so every method here fails plainly if one is
// ever called off the web.
class QueueApiClient {
  QueueApiClient({dynamic tokenStore, dynamic httpClient})
      : tokenStore = tokenStore;

  /// Kept as a field (untyped off the web) so QueueScreen
  /// can hand the session store to its runs client fallback
  /// in both graphs.
  final dynamic tokenStore;

  Future<QueueSnapshot> fetchQueue() {
    throw UnsupportedError('The queue client is available on the web.');
  }

  Future<RunRecord> startReview(String pendingId) {
    throw UnsupportedError('The queue client is available on the web.');
  }

  Future<void> markSeen(String runId) {
    throw UnsupportedError('The queue client is available on the web.');
  }
}
