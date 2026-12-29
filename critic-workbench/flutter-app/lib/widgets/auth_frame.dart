import 'package:flutter/material.dart';

import '../refresh/app_refresher.dart';
import '../theme/app_theme.dart';
import 'app_card.dart';
import 'pull_refresh.dart';

// The dimmed ground the auth popup sits on: the page background
// darkened, so the card reads as a box over the site rather than
// another page of it.
const Color _backdrop = Color(0xFF120A26);

// The public auth screens share one frame. Since 2026-11-04 the
// frame presents as a centered popup, the family rule from the
// marketing site: signing in is filling in a box in the middle of
// the screen, with an X to close back to the landing, and the box
// scrolls inside itself on screens too short to hold it. The flows
// inside (email step, code step) are untouched by the presentation.
class AuthFrame extends StatelessWidget {
  const AuthFrame({
    super.key,
    required this.title,
    required this.body,
    required this.child,
    required this.onBack,
    this.icon = Icons.lock_outline,
  });

  final String title;
  final String body;
  final Widget child;
  final VoidCallback onBack;
  final IconData icon;

  @override
  Widget build(BuildContext context) {
    return Scaffold(
      backgroundColor: _backdrop,
      body: SafeArea(
        // The auth screens hold no data to reload, so the pull is
        // a full cache-clearing reload of this same page. It covers
        // login, setup, and signup, which all share this frame.
        child: PullRefresh(
          onRefresh: AppRefresher.forceReload,
          child: LayoutBuilder(
            builder: (BuildContext context, BoxConstraints viewport) {
              return SingleChildScrollView(
                physics: const AlwaysScrollableScrollPhysics(),
                child: ConstrainedBox(
                  constraints: BoxConstraints(minHeight: viewport.maxHeight),
                  child: Center(
                    child: Padding(
                      padding: const EdgeInsets.symmetric(
                        horizontal: 20,
                        vertical: 24,
                      ),
                      child: ConstrainedBox(
                        constraints: const BoxConstraints(maxWidth: 520),
                        child: Column(
                          mainAxisSize: MainAxisSize.min,
                          crossAxisAlignment: CrossAxisAlignment.stretch,
                          children: <Widget>[
                            AppCard(
                              color: AppColors.surfaceRaised,
                              padding: const EdgeInsets.all(28),
                              child: Column(
                                crossAxisAlignment: CrossAxisAlignment.start,
                                children: <Widget>[
                                  Row(
                                    crossAxisAlignment:
                                        CrossAxisAlignment.start,
                                    children: <Widget>[
                                      Container(
                                        width: 50,
                                        height: 50,
                                        decoration: BoxDecoration(
                                          color: AppColors.accentSoft,
                                          borderRadius: BorderRadius.circular(
                                              AppGeometry.panelRadius),
                                          border: Border.all(
                                            color: AppColors.accent,
                                            width:
                                                AppGeometry.controlBorderWidth,
                                          ),
                                          boxShadow: const <BoxShadow>[
                                            AppGeometry.hardShadowSmall,
                                          ],
                                        ),
                                        child: Icon(
                                          icon,
                                          color: AppColors.text,
                                          size: 24,
                                        ),
                                      ),
                                      const Spacer(),
                                      IconButton(
                                        onPressed: onBack,
                                        tooltip: 'Close',
                                        icon: const Icon(Icons.close),
                                      ),
                                    ],
                                  ),
                                  const SizedBox(height: 22),
                                  Text(
                                    title,
                                    style: Theme.of(context)
                                        .textTheme
                                        .headlineMedium,
                                  ),
                                  const SizedBox(height: 10),
                                  Text(
                                    body,
                                    style:
                                        Theme.of(context).textTheme.bodyMedium,
                                  ),
                                  const SizedBox(height: 26),
                                  child,
                                ],
                              ),
                            ),
                            const SizedBox(height: 18),
                            const Text(
                              'critic.alphaflux.net',
                              textAlign: TextAlign.center,
                              style: TextStyle(
                                color: AppColors.muted,
                                fontSize: 12,
                              ),
                            ),
                          ],
                        ),
                      ),
                    ),
                  ),
                ),
              );
            },
          ),
        ),
      ),
    );
  }
}
