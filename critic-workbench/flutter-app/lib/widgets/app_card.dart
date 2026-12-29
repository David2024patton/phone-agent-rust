import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';

import '../theme/app_theme.dart';

// Shared card geometry keeps every module on the same visual grid:
// a chunky radius, a thick border, and the shared hard shadow. The
// hero flag marks the one welcome or hero card on a screen, which
// takes the larger hero radius; every other card takes the
// standard radius. The widget inspector exposes those values
// through debugFillProperties below, so a geometry regression can
// be diagnosed from DevTools instead of guessed from a screenshot.
class AppCard extends StatelessWidget {
  const AppCard({
    super.key,
    required this.child,
    this.padding = const EdgeInsets.all(24),
    this.color = AppColors.surface,
    this.borderColor = AppColors.border,
    this.hero = false,
  });

  final Widget child;
  final EdgeInsetsGeometry padding;
  final Color color;
  final Color borderColor;
  final bool hero;

  double get _radius =>
      hero ? AppGeometry.heroRadius : AppGeometry.cardRadius;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: double.infinity,
      padding: padding,
      decoration: BoxDecoration(
        color: color,
        borderRadius: BorderRadius.circular(_radius),
        border: Border.all(
          color: borderColor,
          width: AppGeometry.cardBorderWidth,
        ),
        boxShadow: const <BoxShadow>[AppGeometry.hardShadow],
      ),
      child: child,
    );
  }

  @override
  void debugFillProperties(DiagnosticPropertiesBuilder properties) {
    super.debugFillProperties(properties);
    properties.add(DiagnosticsProperty<double>('cardRadius', _radius));
    properties.add(
      DiagnosticsProperty<double>(
        'cardBorderWidth',
        AppGeometry.cardBorderWidth,
      ),
    );
    properties.add(
      DiagnosticsProperty<Offset>(
        'hardShadowOffset',
        AppGeometry.hardShadowOffset,
      ),
    );
  }
}
