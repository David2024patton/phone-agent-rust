import 'package:flutter/material.dart';

import '../theme/app_theme.dart';
import 'app_card.dart';

// The one popup scaffold for the whole app, so every popup shares
// the same shape instead of each screen hand-copying it: a
// transparent Dialog supplies the scrim and the centering, the
// width is capped and the height is capped at 88 percent of the
// screen, and the body scrolls inside itself. The child passed in
// is the visual popup, a complete card; the X pinned over the
// card's top right corner is the only close control. There is no
// "Close" word button anywhere in this shape. A tap on the scrim
// or the system back button also closes, as Dialog provides.
//
// The X sits over the card's top right padding area, clear of the
// first line of card content, with the theme surface color behind
// the icon so the button reads as part of the card itself.
Future<T?> showAppPopup<T>(
  BuildContext context, {
  required Widget child,
  double maxWidth = 560,
}) {
  return showDialog<T>(
    context: context,
    builder: (BuildContext dialogContext) {
      return Dialog(
        backgroundColor: Colors.transparent,
        elevation: 0,
        insetPadding: const EdgeInsets.symmetric(horizontal: 16, vertical: 24),
        child: ConstrainedBox(
          constraints: BoxConstraints(
            maxWidth: maxWidth,
            maxHeight: MediaQuery.sizeOf(dialogContext).height * 0.88,
          ),
          child: Stack(
            children: <Widget>[
              SingleChildScrollView(child: child),
              Positioned(
                top: 10,
                right: 10,
                child: IconButton(
                  onPressed: () => Navigator.of(dialogContext).pop(),
                  tooltip: 'Close',
                  icon: const Icon(Icons.close),
                  style: IconButton.styleFrom(
                    backgroundColor: AppColors.surface,
                  ),
                ),
              ),
            ],
          ),
        ),
      );
    },
  );
}

// The one error surface for the whole app, signed-in screens and
// the auth screens alike (the refusal rule, Critic 6 record 46):
// every refusal and failure pops up in
// this box and says plainly what is wrong. Errors never render as
// small inline lines under a button or as transient snackbars.
// The card keeps the popup scaffold's shape: the scaffold's X is
// the only close control.
Future<void> showErrorPopup(
  BuildContext context,
  String message, {
  String title = 'Something went wrong',
}) {
  return showAppPopup<void>(
    context,
    child: AppCard(
      color: AppColors.surfaceRaised,
      padding: const EdgeInsets.all(22),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Row(
            children: <Widget>[
              const Icon(
                Icons.error_outline,
                color: AppColors.danger,
                size: 22,
              ),
              const SizedBox(width: 10),
              Expanded(
                child: Text(
                  title,
                  style: const TextStyle(
                    color: AppColors.text,
                    fontSize: 17,
                    fontWeight: FontWeight.w800,
                  ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 10),
          Text(
            message,
            style: const TextStyle(
              color: AppColors.text,
              fontSize: 14.5,
              height: 1.5,
            ),
          ),
        ],
      ),
    ),
  );
}
