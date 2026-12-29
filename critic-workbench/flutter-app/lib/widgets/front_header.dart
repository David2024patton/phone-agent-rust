import 'package:flutter/material.dart';

import '../theme/app_theme.dart';
import 'brand_mark.dart';

// One slim front-of-house header shared by the landing and the auth
// screens, in the streaming-app arrangement David picked from
// alphaflux.net: brand on the left, one pill action on the right,
// and an optional row of category pills scrolling sideways under
// it. The pills are anchors into the page, never a second menu.
class FrontHeader extends StatelessWidget {
  const FrontHeader({
    super.key,
    required this.primaryLabel,
    required this.onPrimary,
    this.pills = const <FrontPill>[],
  });

  final String primaryLabel;
  final VoidCallback onPrimary;
  final List<FrontPill> pills;

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: <Widget>[
        Row(
          children: <Widget>[
            BrandMark(size: MediaQuery.sizeOf(context).width < 700 ? 38 : 44),
            const SizedBox(width: 12),
            const Expanded(child: _Wordmark()),
            ElevatedButton(
              onPressed: onPrimary,
              child: Text(primaryLabel),
            ),
          ],
        ),
        if (pills.isNotEmpty) ...<Widget>[
          const SizedBox(height: 16),
          SizedBox(
            height: MediaQuery.sizeOf(context).width < 700 ? 50 : 56,
            child: ListView.separated(
              scrollDirection: Axis.horizontal,
              padding: const EdgeInsets.only(right: 8, bottom: 8),
              itemCount: pills.length,
              separatorBuilder: (BuildContext context, int index) =>
                  const SizedBox(width: 10),
              itemBuilder: (BuildContext context, int index) =>
                  _PillButton(pill: pills[index]),
            ),
          ),
        ],
      ],
    );
  }
}

class _Wordmark extends StatelessWidget {
  const _Wordmark();

  @override
  Widget build(BuildContext context) {
    final bool phone = MediaQuery.sizeOf(context).width < 700;
    return Text.rich(
      TextSpan(
        children: <TextSpan>[
          TextSpan(text: 'CORTEX '),
          TextSpan(
            text: 'CRITIC',
            style: TextStyle(color: AppColors.accent),
          ),
          TextSpan(text: ' WORKBENCH'),
        ],
      ),
      maxLines: 2,
      style: TextStyle(
        color: AppColors.text,
        fontSize: phone ? 13.5 : 15,
        fontWeight: FontWeight.w900,
        letterSpacing: phone ? 1.4 : 2,
      ),
    );
  }
}

// A category pill: a label and where it takes you on the page.
class FrontPill {
  const FrontPill({required this.label, required this.onTap, this.icon});

  final String label;
  final VoidCallback onTap;
  final IconData? icon;
}

class _PillButton extends StatelessWidget {
  const _PillButton({required this.pill});

  final FrontPill pill;

  @override
  Widget build(BuildContext context) {
    final bool phone = MediaQuery.sizeOf(context).width < 700;
    // The fill color lives in the decoration itself, not in a
    // Material underneath: with a transparent decoration the black
    // hard shadow bleeds through the pill's whole interior and the
    // label lands on black.
    return GestureDetector(
      onTap: pill.onTap,
      child: Container(
        padding: EdgeInsets.symmetric(horizontal: phone ? 15 : 18, vertical: phone ? 10 : 12),
        decoration: BoxDecoration(
          color: AppColors.text,
          borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
          border: Border.all(
            color: AppColors.black,
            width: AppGeometry.controlBorderWidth,
          ),
          boxShadow: const <BoxShadow>[AppGeometry.hardShadowSmall],
        ),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            if (pill.icon != null) ...<Widget>[
              Icon(pill.icon, size: 18, color: AppColors.background),
              const SizedBox(width: 8),
            ],
            Text(
              pill.label,
              style: TextStyle(
                color: AppColors.background,
                fontSize: phone ? 13 : 14,
                fontWeight: FontWeight.w800,
              ),
            ),
          ],
        ),
      ),
    );
  }
}
