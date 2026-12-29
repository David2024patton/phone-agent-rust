import 'package:flutter/material.dart';

import '../theme/app_theme.dart';

// A drawn target mark gives the product a stable identity without using an
// image asset or an emoji.
class BrandMark extends StatelessWidget {
  const BrandMark({super.key, this.size = 44});

  final double size;

  @override
  Widget build(BuildContext context) {
    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        color: AppColors.surfaceRaised,
        borderRadius: BorderRadius.circular(size * 0.34),
        border: Border.all(
          color: AppColors.borderStrong,
          width: AppGeometry.controlBorderWidth,
        ),
        boxShadow: const <BoxShadow>[AppGeometry.hardShadowSmall],
      ),
      child: CustomPaint(
        painter: _BrandMarkPainter(),
        size: Size.square(size),
      ),
    );
  }
}

class _BrandMarkPainter extends CustomPainter {
  @override
  void paint(Canvas canvas, Size size) {
    final Offset center = Offset(size.width / 2, size.height / 2);
    final Paint ring = Paint()
      ..style = PaintingStyle.stroke
      ..strokeCap = StrokeCap.round;

    ring.color = AppColors.accent;
    ring.strokeWidth = size.width * 0.065;
    canvas.drawArc(
      Rect.fromCircle(center: center, radius: size.width * 0.30),
      -0.45,
      4.15,
      false,
      ring,
    );

    ring.color = AppColors.muted;
    ring.strokeWidth = size.width * 0.045;
    canvas.drawArc(
      Rect.fromCircle(center: center, radius: size.width * 0.19),
      2.35,
      4.35,
      false,
      ring,
    );

    final Paint core = Paint()..color = AppColors.success;
    canvas.drawCircle(center, size.width * 0.075, core);
  }

  @override
  bool shouldRepaint(covariant _BrandMarkPainter oldDelegate) => false;
}
