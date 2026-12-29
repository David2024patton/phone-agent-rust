// Dashboard value parsing and label helpers: part of the
// dashboard library (modularity lane, Lane 8, Critic 8,
// record 65).
part of '../dashboard_screen.dart';

String _stringValue(
  Map<String, dynamic> json,
  String key, {
  List<String> fallbacks = const <String>[],
}) {
  for (final String candidate in <String>[key, ...fallbacks]) {
    final Object? value = json[candidate];
    if (value is String && value.isNotEmpty) {
      return value;
    }
  }
  return '';
}

DateTime? _dateValue(
  Map<String, dynamic> json,
  String key, {
  List<String> fallbacks = const <String>[],
}) {
  for (final String candidate in <String>[key, ...fallbacks]) {
    final Object? value = json[candidate];
    if (value is String) {
      final DateTime? parsed = DateTime.tryParse(value);
      if (parsed != null) {
        return parsed;
      }
    }
  }
  return null;
}

int _intValue(
  Map<String, dynamic> json,
  String key, {
  List<String> fallbacks = const <String>[],
}) {
  return _intValueOrNull(json, key, fallbacks: fallbacks) ?? 0;
}

int? _intValueOrNull(
  Map<String, dynamic> json,
  String key, {
  List<String> fallbacks = const <String>[],
}) {
  for (final String candidate in <String>[key, ...fallbacks]) {
    final Object? value = json[candidate];
    if (value is int) {
      return value;
    }
    if (value is num) {
      return value.toInt();
    }
    if (value is String) {
      final int? parsed = int.tryParse(value);
      if (parsed != null) {
        return parsed;
      }
    }
  }
  return null;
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

Map<String, dynamic> _mapValue(
  Map<String, dynamic> json,
  String key, {
  List<String> fallbacks = const <String>[],
}) {
  for (final String candidate in <String>[key, ...fallbacks]) {
    final Object? value = json[candidate];
    if (value is Map<String, dynamic>) {
      return value;
    }
  }
  return const <String, dynamic>{};
}

List<Map<String, dynamic>> _listValue(
  Map<String, dynamic> json,
  String key, {
  List<String> fallbacks = const <String>[],
}) {
  for (final String candidate in <String>[key, ...fallbacks]) {
    final Object? value = json[candidate];
    if (value is List<dynamic>) {
      return value.whereType<Map<String, dynamic>>().toList(growable: false);
    }
  }
  return const <Map<String, dynamic>>[];
}

// Candy palette (concept 31 direction, 2026-10-30): the profile color
// choices a user picks from. The hex string is what PATCH /api/me stores.
const List<({String hex, String label})> kCandyPalette =
    <({String hex, String label})>[
  (hex: '#FF5DA2', label: 'Candy pink'),
  (hex: '#29D3EE', label: 'Candy cyan'),
  (hex: '#FFD23F', label: 'Candy yellow'),
  (hex: '#7BE495', label: 'Candy green'),
  (hex: '#B388FF', label: 'Candy violet'),
  (hex: '#FF9F43', label: 'Candy orange'),
];

Color? parseHexColor(String hex) {
  String value = hex.trim();
  if (value.startsWith('#')) {
    value = value.substring(1);
  }
  if (value.length != 6) {
    return null;
  }
  final int? parsed = int.tryParse(value, radix: 16);
  if (parsed == null) {
    return null;
  }
  return Color(0xFF000000 | parsed);
}

String initialsFor(String name, String email) {
  final List<String> words = name
      .trim()
      .split(RegExp(r'\s+'))
      .where((String word) => word.isNotEmpty)
      .toList(growable: false);
  if (words.length >= 2) {
    return (words[0][0] + words[1][0]).toUpperCase();
  }
  if (words.length == 1 && words[0].length >= 2) {
    return words[0].substring(0, 2).toUpperCase();
  }
  if (words.length == 1) {
    return words[0].toUpperCase();
  }
  if (email.isNotEmpty) {
    return email.substring(0, 1).toUpperCase();
  }
  return '?';
}

const List<String> _monthNames = <String>[
  'Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun',
  'Jul', 'Aug', 'Sep', 'Oct', 'Nov', 'Dec',
];

String formatDate(DateTime? value) {
  if (value == null) {
    return 'Not recorded';
  }
  final DateTime local = value.toLocal();
  return '${_monthNames[local.month - 1]} ${local.day}, ${local.year}';
}

String formatTimestamp(DateTime? value) {
  if (value == null) {
    return 'Time not recorded';
  }
  final DateTime local = value.toLocal();
  final int hour12 = local.hour % 12 == 0 ? 12 : local.hour % 12;
  final String minute = local.minute.toString().padLeft(2, '0');
  final String period = local.hour < 12 ? 'AM' : 'PM';
  return '${formatDate(local)}, $hour12:$minute $period';
}

// Activity kinds arrive as machine words; the history list shows plain
// words instead. Known families map to friendly labels, anything else
// is de-snaked and capitalized rather than hidden.
String plainKindLabel(String kind) {
  final String normalized = kind.trim().toLowerCase();
  if (normalized.isEmpty) {
    return 'Activity';
  }
  if (normalized.contains('signup') || normalized.contains('register')) {
    return 'Account created';
  }
  if (normalized.contains('login') || normalized.contains('signin')) {
    return 'Signed in';
  }
  if (normalized.contains('logout')) {
    return 'Signed out';
  }
  if (normalized.contains('website') || normalized.contains('domain')) {
    return 'Website tracked';
  }
  if (normalized.contains('run')) {
    return 'Critic run';
  }
  if (normalized.contains('upload')) {
    return 'Upload';
  }
  if (normalized.contains('gate') || normalized.contains('verdict')) {
    return 'Gate check';
  }
  if (normalized.contains('key')) {
    return 'API key';
  }
  if (normalized.contains('profile') || normalized.contains('avatar')) {
    return 'Profile updated';
  }
  final String spaced = normalized.replaceAll(RegExp(r'[_\-]+'), ' ').trim();
  if (spaced.isEmpty) {
    return 'Activity';
  }
  return spaced[0].toUpperCase() + spaced.substring(1);
}

IconData iconForKind(String kind) {
  final String normalized = kind.toLowerCase();
  if (normalized.contains('signup') || normalized.contains('register')) {
    return Icons.person_add_outlined;
  }
  if (normalized.contains('login') || normalized.contains('signin')) {
    return Icons.login_outlined;
  }
  if (normalized.contains('website') || normalized.contains('domain')) {
    return Icons.language_outlined;
  }
  if (normalized.contains('run')) {
    return Icons.fact_check_outlined;
  }
  if (normalized.contains('upload')) {
    return Icons.cloud_upload_outlined;
  }
  if (normalized.contains('gate') || normalized.contains('verdict')) {
    return Icons.verified_outlined;
  }
  if (normalized.contains('key')) {
    return Icons.vpn_key_outlined;
  }
  return Icons.history_outlined;
}

bool isPrivilegedRole(String role) {
  final String normalized = role.trim().toLowerCase();
  return normalized == 'owner' || normalized == 'admin';
}

String roleWord(String role) {
  return isPrivilegedRole(role) ? 'Owner' : 'Member';
}
