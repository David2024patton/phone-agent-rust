// App update checks for pull to refresh: clears this origin's
// Cache Storage and asks the service worker registration to look
// for a newer app build. When an updated worker is already
// waiting, it is activated and the page reloads; the URL hash keeps
// the user on the same view across the reload. Everything here is
// best effort by design: every step is guarded, a failure anywhere
// is a quiet no-op, and nothing in this module may ever throw into
// a screen's refresh.
//
// The service worker and cache bridges go through dynamic calls on
// purpose: the dart:html surface for them has shifted between SDK
// releases, and a typed call that one SDK renamed would break the
// build for a feature that must degrade silently instead.
//
// This is the web implementation; app_refresher.dart exports it
// only where dart:html exists and a no-op twin elsewhere, so
// non-web code (including VM widget tests) can import the seam
// without pulling in the browser library.
import 'dart:html' as html;

import 'package:flutter/foundation.dart';

abstract final class AppRefresher {
  /// Clears cached app files and checks for an updated service
  /// worker. Returns true only when an updated worker was waiting
  /// and a reload was triggered; false means the running build is
  /// current (or the check could not run) and the page stays put.
  static Future<bool> checkForAppUpdate() async {
    if (!kIsWeb) {
      return false;
    }
    try {
      await clearCaches();
      final dynamic registration = await _registration();
      if (registration == null) {
        return false;
      }
      try {
        await registration.update();
      } catch (_) {
        // The update probe is opportunistic; a waiting worker from
        // an earlier probe still counts below.
      }
      final dynamic waiting = registration.waiting;
      if (waiting == null) {
        return false;
      }
      try {
        // Flutter's service worker answers to both spellings across
        // versions; sending both is harmless.
        waiting.postMessage('skipWaiting');
        waiting.postMessage(<String, String>{'type': 'SKIP_WAITING'});
      } catch (_) {
        // Activation is a request, not a guarantee; the reload
        // below still lands on the freshest files the caches and
        // the network can offer.
      }
      await Future<void>.delayed(const Duration(milliseconds: 400));
      html.window.location.reload();
      return true;
    } catch (_) {
      return false;
    }
  }

  /// The public screens' pull: drop every cached file, unregister
  /// the service worker so the next load registers the freshest
  /// one, then reload the same location. Always reloads on web,
  /// even when an individual step fails.
  static Future<void> forceReload() async {
    if (!kIsWeb) {
      return;
    }
    try {
      await clearCaches();
    } catch (_) {
      // Reloading with warm caches still beats not reloading.
    }
    try {
      final dynamic registration = await _registration();
      if (registration != null) {
        await registration.unregister();
      }
    } catch (_) {
      // The bootstrap re-registers on load either way.
    }
    try {
      html.window.location.reload();
    } catch (_) {
      // Nothing sensible remains to do if even reload is refused.
    }
  }

  /// The data screens' pull: reload the screen's data first, then
  /// run the update check. The data reload's own outcome never
  /// blocks the update check.
  static Future<void> refreshDataThenCheck(
    Future<void> Function() reloadData,
  ) async {
    try {
      await reloadData();
    } catch (_) {
      // Screens surface their own load errors; the pull only
      // guarantees the update check still runs.
    }
    await checkForAppUpdate();
  }

  /// Deletes every Cache Storage entry for this origin.
  static Future<void> clearCaches() async {
    if (!kIsWeb) {
      return;
    }
    final dynamic caches = (html.window as dynamic).caches;
    if (caches == null) {
      return;
    }
    final List<dynamic> names = await caches.keys() as List<dynamic>;
    for (final dynamic name in names) {
      await caches.delete(name);
    }
  }

  static Future<dynamic> _registration() async {
    final dynamic container =
        (html.window.navigator as dynamic).serviceWorker;
    if (container == null) {
      return null;
    }
    return container.getRegistration();
  }
}
