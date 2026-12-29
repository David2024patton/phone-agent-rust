import 'dart:convert';
import 'dart:js_interop';

import 'prescan_models.dart';

// The web pre-scan client: a thin dart:js_interop binding
// over window.CriticEngineHost, the browser host in
// web/engine_host.js. That host instantiates the same
// critic_engine.wasm the server runs in wazero and speaks
// the spec 2.5 ABI; this file only passes JSON strings
// across the seam and parses what comes back. No rule logic
// lives here.

extension type _CriticEngineHostJS._(JSObject _) implements JSObject {
  external JSPromise<JSString> evalRequest(JSString requestJson);
  external JSPromise<JSString> seedRules();
}

@JS('CriticEngineHost')
external _CriticEngineHostJS get _engineHost;

class PrescanClient {
  const PrescanClient();

  /// The module's own seed pack, parsed from the seed_rules
  /// export. This is the rule set a pre-scan uses until the
  /// user pastes a downloaded bundle instead.
  Future<List<dynamic>> seedRules() async {
    final JSString raw = await _engineHost.seedRules().toDart;
    final dynamic doc = jsonDecode(raw.toDart);
    if (doc is! List<dynamic>) {
      throw StateError('The engine seed export did not return a rule list.');
    }
    return doc;
  }

  /// Evaluates one EvalRequest JSON document and parses the
  /// engine's raw result.
  Future<PrescanResult> evaluate(String requestJson) async {
    final JSString raw =
        await _engineHost.evalRequest(requestJson.toJS).toDart;
    return PrescanResult.fromResultJson(raw.toDart);
  }
}
