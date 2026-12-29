// Non-web twin of app_refresher_web.dart: there is no service
// worker or Cache Storage off the web, so the update check is a
// no-op, exactly as the web implementation behaves when kIsWeb is
// false. refreshDataThenCheck still runs the caller's data reload;
// only the update check drops out. app_refresher.dart exports this
// file wherever dart:html does not exist, which is also what lets
// VM widget tests import widgets that sit inside a pull-to-refresh
// frame.
abstract final class AppRefresher {
  /// No app update can be waiting off the web; always false.
  static Future<bool> checkForAppUpdate() async {
    return false;
  }

  /// Nothing to clear or reload off the web.
  static Future<void> forceReload() async {}

  /// Runs the data reload, then has no update check to run.
  static Future<void> refreshDataThenCheck(
    Future<void> Function() reloadData,
  ) async {
    try {
      await reloadData();
    } catch (_) {
      // Screens surface their own load errors.
    }
  }

  /// No Cache Storage exists off the web.
  static Future<void> clearCaches() async {}
}
