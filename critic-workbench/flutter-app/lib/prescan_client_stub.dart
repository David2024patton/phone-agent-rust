import 'prescan_models.dart';

// Non-web stand-in for the pre-scan client, mirroring
// queue_client_stub.dart: the real client drives the rule
// engine wasm through the browser host in web/engine_host.js,
// which does not exist off the web. VM tests exercise the
// models and the request builder, never a live client, so
// every method here fails plainly if one is ever called off
// the web.
class PrescanClient {
  const PrescanClient();

  Future<List<dynamic>> seedRules() {
    throw UnsupportedError('The pre-scan client is available on the web.');
  }

  Future<PrescanResult> evaluate(String requestJson) {
    throw UnsupportedError('The pre-scan client is available on the web.');
  }
}
