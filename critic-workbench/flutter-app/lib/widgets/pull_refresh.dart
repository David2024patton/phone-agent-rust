import 'package:flutter/material.dart';

// Pull to refresh wrapper for a screen's primary scroll view, so
// every page in the app answers the same mobile gesture the same
// way. The wrapped scroll view must use
// AlwaysScrollableScrollPhysics, otherwise the gesture never
// starts on content shorter than the screen; every screen in the
// app sets it where it builds its scroll view.
class PullRefresh extends StatelessWidget {
  const PullRefresh({super.key, required this.onRefresh, required this.child});

  /// Runs the screen's refresh. The indicator stays up until the
  /// returned future completes.
  final Future<void> Function() onRefresh;

  /// The screen's primary scroll view.
  final Widget child;

  @override
  Widget build(BuildContext context) {
    return RefreshIndicator(onRefresh: onRefresh, child: child);
  }
}
