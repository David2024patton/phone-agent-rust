// The server-wide judge route switch, behind GET and PUT
// /api/admin/judge-route (admin only). This lives in its own
// library, apart from the dashboard screen that renders it,
// for the same reason provider_settings.dart does: the screen
// file pulls in web-only code a VM test can never load, and
// the contract here (response keys, the three positions, the
// row wording) deserves tests against the real code.
//
// The switch picks which route every "server default" run on
// this workbench judges through. The server never returns a
// key value; each position reports only whether its key is
// set, exactly like the other key status lines.

// One position of the switch, as the read door reports it.
class JudgeRouteOption {
  const JudgeRouteOption({
    required this.route,
    required this.endpoint,
    required this.model,
    required this.keySet,
  });

  final String route;
  final String endpoint;
  final String model;
  final bool keySet;

  factory JudgeRouteOption.fromJson(Map<String, dynamic> json) {
    return JudgeRouteOption(
      route: _stringValue(json, 'route'),
      endpoint: _stringValue(json, 'endpoint'),
      model: _stringValue(json, 'model'),
      keySet: _boolValue(json, 'key_set', fallbacks: <String>['keySet']),
    );
  }
}

// The whole switch state: the position in force plus every
// position's facts.
class JudgeRouteSettings {
  const JudgeRouteSettings({required this.route, required this.routes});

  final String route;
  final List<JudgeRouteOption> routes;

  factory JudgeRouteSettings.fromJson(Map<String, dynamic> json) {
    final List<JudgeRouteOption> routes = <JudgeRouteOption>[];
    final Object? raw = json['routes'];
    if (raw is List) {
      for (final Object? entry in raw) {
        if (entry is Map<String, dynamic>) {
          routes.add(JudgeRouteOption.fromJson(entry));
        }
      }
    }
    final String route = _stringValue(json, 'route');
    return JudgeRouteSettings(
      route: route.isEmpty ? kJudgeRouteDefault : route,
      routes: routes,
    );
  }

  JudgeRouteOption? optionFor(String route) {
    for (final JudgeRouteOption option in routes) {
      if (option.route == route) {
        return option;
      }
    }
    return null;
  }
}

// The position in force when the server has never been told
// otherwise; mirrors the Go default in internal/judgeroute.
const String kJudgeRouteDefault = 'mimo_paygo';

// The three positions the switch offers, in the order the
// settings card presents them. The value is what the API
// stores; the label and note are what the admin reads.
const List<({String value, String label, String note})> kJudgeRouteChoices =
    <({String value, String label, String note})>[
  (
    value: 'local',
    label: 'Local model',
    note: 'The Qwen3-4B judge on this server. No API cost; critics run one at a time.',
  ),
  (
    value: 'mimo_paygo',
    label: 'MiMo pay as you go',
    note: 'Xiaomi MiMo billed per token against the account balance.',
  ),
  (
    value: 'mimo_plan',
    label: 'MiMo Token Plan',
    note: 'Xiaomi MiMo against the Token Plan quota window.',
  ),
];

String judgeRouteLabel(String value) {
  for (final ({String value, String label, String note}) choice
      in kJudgeRouteChoices) {
    if (choice.value == value) {
      return choice.label;
    }
  }
  return 'MiMo pay as you go';
}

String judgeRouteNote(String value) {
  for (final ({String value, String label, String note}) choice
      in kJudgeRouteChoices) {
    if (choice.value == value) {
      return choice.note;
    }
  }
  return '';
}

// The settings block's status line for one position: its
// model and endpoint, and whether its key is saved. The local
// position needs no key, so its line says so instead of
// reporting a key state that does not apply.
String judgeRouteOptionStatus(JudgeRouteOption? option, String route) {
  if (option == null) {
    return 'Status: could not be checked';
  }
  if (route == 'local') {
    return '${option.model}, ${option.endpoint}. No key needed.';
  }
  final String key = option.keySet ? 'Key set' : 'No key set';
  return '${option.model}, ${option.endpoint}. $key.';
}

String _stringValue(Map<String, dynamic> json, String key) {
  final Object? value = json[key];
  return value is String ? value : '';
}

bool _boolValue(
  Map<String, dynamic> json,
  String key, {
  List<String> fallbacks = const <String>[],
}) {
  for (final String candidate in <String>[key, ...fallbacks]) {
    final Object? value = json[candidate];
    if (value is bool) {
      return value;
    }
  }
  return false;
}
