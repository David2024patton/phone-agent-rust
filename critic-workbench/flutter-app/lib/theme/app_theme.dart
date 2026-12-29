import 'package:flutter/material.dart';

// The palette stays explicit because the workbench has a product identity
// that should not drift when framework defaults change.
abstract final class AppColors {
  // Candy palette, app-wide (the liquid candy brain map family):
  // deep purple ground, candy pink primary, candy cyan and yellow
  // as secondary accents, glossy lavender text. Every text color
  // clears 4.5:1 on every surface by measurement: text 11.8+,
  // muted 7.0+, faint 5.3+, pink text 7.3+, cyan text 9.6+,
  // success 8.5+, warn 9.2+, danger 4.9+. accent and accent2 are
  // fills, borders, icons, and large display type; small text in
  // those hues uses the lightened text-safe variants accentText
  // and accent2Text below.
  static const Color background = Color(0xFF1B1035);
  static const Color surface = Color(0xFF231344);
  static const Color surfaceRaised = Color(0xFF2B1852);
  static const Color surfaceSoft = Color(0xFF34205F);
  // Card borders carry the candy membrane edge: border measures
  // 3.29:1 against the page background and 3.09:1 against surface;
  // borderStrong measures 3.51:1 or better on every surface.
  static const Color border = Color(0xFF7159BC);
  static const Color borderStrong = Color(0xFF8A6FD6);
  // Bottom navigation surface and top border: the bar must read as
  // its own surface against the page. navSurface measures 1.59:1
  // against the page background and navBorder 5.58:1 against it,
  // so the bar reads as its own surface with a bright candy line
  // on top.
  static const Color navSurface = Color(0xFF422A7D);
  static const Color navBorder = Color(0xFF9D7FE0);
  static const Color text = Color(0xFFF3EFFF);
  static const Color muted = Color(0xFFC2B5EA);
  // Faint stays visibly below muted in the hierarchy and still
  // clears 4.5:1 on the lightest surfaces it sits on: 5.57:1 on
  // surfaceSoft and 5.38:1 on successSoft.
  static const Color faint = Color(0xFFAB9BDC);
  static const Color accent = Color(0xFFFF5DA2);
  static const Color onAccent = Color(0xFF2A0A1E);
  static const Color accentSoft = Color(0xFF3F1531);
  // Text-safe lightened pink for small text: 8.51:1 on accentSoft
  // and 7.64:1 on surfaceSoft, where the raw accent measures
  // 5.38:1 and 4.84:1 and reads as a fill first.
  static const Color accentText = Color(0xFFFFA6CE);
  static const Color accent2 = Color(0xFF29D3EE);
  static const Color accent2Soft = Color(0xFF12303E);
  // Text-safe lightened cyan for small text: 10.02:1 on
  // accent2Soft and 10.02:1 on surfaceSoft, where the raw accent2
  // measures 7.67:1 on its own soft surface.
  static const Color accent2Text = Color(0xFF8FE9FB);
  static const Color success = Color(0xFF7BE495);
  static const Color successSoft = Color(0xFF14352A);
  static const Color warn = Color(0xFFFFD23F);
  static const Color warnSoft = Color(0xFF3B2C0E);
  static const Color danger = Color(0xFFFF7070);
  static const Color dangerSoft = Color(0xFF3D1626);
  static const Color white = Color(0xFFFFFFFF);
  static const Color black = Color(0xFF000000);
}

abstract final class AppSpacing {
  static const double unit = 8;
  static const double small = 8;
  static const double medium = 16;
  static const double large = 24;
  static const double xLarge = 32;
  static const double xxLarge = 48;
}

// Shared Sunny Pop structure, translated into this product's own
// candy palette: chunky radii, thick borders, pill controls, and a
// hard offset shadow. These are geometry only. The palette values
// above stay exactly as they are.
abstract final class AppGeometry {
  static const double cardRadius = 20;
  static const double heroRadius = 24;
  static const double panelRadius = 20;
  static const double inputRadius = 20;
  static const double dialogRadius = 24;
  static const double artRadius = 18;
  static const double pillRadius = 999;
  static const double cardBorderWidth = 2;
  static const double controlBorderWidth = 2.5;
  static const Offset hardShadowOffset = Offset(6, 6);

  static const BoxShadow hardShadow = BoxShadow(
    color: AppColors.black,
    offset: hardShadowOffset,
    blurRadius: 0,
  );

  static const BoxShadow hardShadowSmall = BoxShadow(
    color: AppColors.black,
    offset: Offset(4, 4),
    blurRadius: 0,
  );
}

abstract final class AppTheme {
  static ThemeData dark() {
    const ColorScheme scheme = ColorScheme(
      brightness: Brightness.dark,
      primary: AppColors.accent,
      onPrimary: AppColors.onAccent,
      secondary: AppColors.success,
      onSecondary: AppColors.background,
      error: AppColors.danger,
      onError: AppColors.onAccent,
      surface: AppColors.surface,
      onSurface: AppColors.text,
      onSurfaceVariant: AppColors.muted,
      outline: AppColors.border,
      outlineVariant: AppColors.borderStrong,
      inverseSurface: AppColors.text,
      onInverseSurface: AppColors.background,
      inversePrimary: AppColors.accent,
      shadow: AppColors.black,
      scrim: AppColors.black,
    );

    return ThemeData(
      useMaterial3: true,
      brightness: Brightness.dark,
      colorScheme: scheme,
      fontFamily: 'Roboto',
      scaffoldBackgroundColor: AppColors.background,
      dividerColor: AppColors.border,
      textTheme: const TextTheme(
        displayMedium: TextStyle(
          color: AppColors.text,
          fontSize: 46,
          fontWeight: FontWeight.w900,
          height: 1.04,
          letterSpacing: 0,
        ),
        headlineLarge: TextStyle(
          color: AppColors.text,
          fontSize: 32,
          fontWeight: FontWeight.w900,
          height: 1.16,
          letterSpacing: 0,
        ),
        headlineMedium: TextStyle(
          color: AppColors.text,
          fontSize: 26,
          fontWeight: FontWeight.w900,
          height: 1.2,
          letterSpacing: 0,
        ),
        titleLarge: TextStyle(
          color: AppColors.text,
          fontSize: 20,
          fontWeight: FontWeight.w800,
          height: 1.3,
          letterSpacing: 0,
        ),
        titleMedium: TextStyle(
          color: AppColors.text,
          fontSize: 16,
          fontWeight: FontWeight.w800,
          height: 1.35,
          letterSpacing: 0,
        ),
        titleSmall: TextStyle(
          color: AppColors.text,
          fontSize: 14,
          fontWeight: FontWeight.w800,
          height: 1.35,
          letterSpacing: 0,
        ),
        bodyLarge: TextStyle(
          color: AppColors.text,
          fontSize: 16,
          height: 1.55,
          letterSpacing: 0,
        ),
        bodyMedium: TextStyle(
          color: AppColors.muted,
          fontSize: 14,
          height: 1.55,
          letterSpacing: 0,
        ),
        bodySmall: TextStyle(
          color: AppColors.faint,
          fontSize: 12,
          height: 1.45,
          letterSpacing: 0,
        ),
        labelLarge: TextStyle(
          color: AppColors.text,
          fontSize: 14,
          fontWeight: FontWeight.w800,
          letterSpacing: 0.8,
        ),
        labelMedium: TextStyle(
          color: AppColors.muted,
          fontSize: 12,
          fontWeight: FontWeight.w800,
          letterSpacing: 0.8,
        ),
      ),
      elevatedButtonTheme: ElevatedButtonThemeData(
        style: ElevatedButton.styleFrom(
          backgroundColor: AppColors.accent,
          foregroundColor: AppColors.onAccent,
          disabledBackgroundColor: AppColors.surfaceSoft,
          disabledForegroundColor: AppColors.faint,
          minimumSize: const Size(44, 52),
          padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 14),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
          ),
          side: const BorderSide(
            color: AppColors.black,
            width: AppGeometry.controlBorderWidth,
          ),
          textStyle: const TextStyle(
            fontFamily: 'Roboto',
            fontSize: 15,
            fontWeight: FontWeight.w900,
            letterSpacing: 0,
          ),
          // No blurred Material shadow: the system's shadow is
          // the hard offset, and a button style cannot carry a
          // BoxShadow, so the pill stands on its border alone
          // rather than a soft elevation shadow.
          elevation: 0,
          shadowColor: Colors.transparent,
        ),
      ),
      outlinedButtonTheme: OutlinedButtonThemeData(
        style: OutlinedButton.styleFrom(
          foregroundColor: AppColors.text,
          disabledForegroundColor: AppColors.faint,
          minimumSize: const Size(44, 52),
          padding: const EdgeInsets.symmetric(horizontal: 22, vertical: 14),
          side: const BorderSide(
            color: AppColors.borderStrong,
            width: AppGeometry.controlBorderWidth,
          ),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
          ),
          textStyle: const TextStyle(
            fontFamily: 'Roboto',
            fontSize: 15,
            fontWeight: FontWeight.w900,
            letterSpacing: 0,
          ),
        ),
      ),
      textButtonTheme: TextButtonThemeData(
        style: TextButton.styleFrom(
          foregroundColor: AppColors.accentText,
          minimumSize: const Size(44, 44),
          padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
          ),
          textStyle: const TextStyle(
            fontFamily: 'Roboto',
            fontSize: 14,
            fontWeight: FontWeight.w800,
            letterSpacing: 0,
          ),
        ),
      ),
      iconButtonTheme: IconButtonThemeData(
        style: IconButton.styleFrom(
          foregroundColor: AppColors.muted,
          minimumSize: const Size(44, 44),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
          ),
        ),
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: AppColors.surfaceRaised,
        contentPadding:
            const EdgeInsets.symmetric(horizontal: 18, vertical: 17),
        labelStyle: const TextStyle(color: AppColors.muted, fontSize: 14),
        hintStyle: const TextStyle(color: AppColors.faint, fontSize: 16),
        floatingLabelStyle: const TextStyle(
          color: AppColors.text,
          fontSize: 13,
          fontWeight: FontWeight.w800,
        ),
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(AppGeometry.inputRadius),
          borderSide: const BorderSide(color: AppColors.border, width: 2),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(AppGeometry.inputRadius),
          borderSide: const BorderSide(color: AppColors.border, width: 2),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(AppGeometry.inputRadius),
          borderSide: const BorderSide(
            color: AppColors.accent,
            width: AppGeometry.controlBorderWidth,
          ),
        ),
        errorBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(AppGeometry.inputRadius),
          borderSide: const BorderSide(color: AppColors.danger, width: 2),
        ),
        focusedErrorBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(AppGeometry.inputRadius),
          borderSide: const BorderSide(
            color: AppColors.danger,
            width: AppGeometry.controlBorderWidth,
          ),
        ),
        errorStyle: const TextStyle(color: AppColors.danger, fontSize: 12),
      ),
      cardTheme: const CardTheme(
        color: AppColors.surface,
        elevation: 0,
        margin: EdgeInsets.zero,
        shape: RoundedRectangleBorder(
          borderRadius:
              BorderRadius.all(Radius.circular(AppGeometry.cardRadius)),
          side: BorderSide(
            color: AppColors.borderStrong,
            width: AppGeometry.cardBorderWidth,
          ),
        ),
      ),
      dialogTheme: const DialogTheme(
        backgroundColor: AppColors.surfaceRaised,
        elevation: 0,
        shape: RoundedRectangleBorder(
          borderRadius:
              BorderRadius.all(Radius.circular(AppGeometry.dialogRadius)),
          side: BorderSide(
            color: AppColors.borderStrong,
            width: AppGeometry.cardBorderWidth,
          ),
        ),
      ),
      chipTheme: ChipThemeData(
        backgroundColor: AppColors.surfaceRaised,
        selectedColor: AppColors.accentSoft,
        side: const BorderSide(color: AppColors.borderStrong, width: 1.5),
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
        ),
        labelStyle: const TextStyle(
          color: AppColors.text,
          fontSize: 13,
          fontWeight: FontWeight.w800,
        ),
        padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 6),
      ),
      navigationBarTheme: NavigationBarThemeData(
        // The bar must never blend into the page: its own lighter
        // surface (1.59:1 against the page background), a solid candy
        // pink indicator with a dark icon on it (6.32:1), and the
        // shell adds a bright top border (5.58:1 against the page
        // background).
        backgroundColor: AppColors.navSurface,
        indicatorColor: AppColors.accent,
        height: 76,
        elevation: 0,
        surfaceTintColor: Colors.transparent,
        labelTextStyle: WidgetStateProperty.resolveWith<TextStyle>(
          (Set<WidgetState> states) {
            return TextStyle(
              color: states.contains(WidgetState.selected)
                  ? AppColors.text
                  : AppColors.muted,
              fontFamily: 'Roboto',
              fontSize: 12,
              fontWeight: FontWeight.w700,
            );
          },
        ),
        iconTheme: WidgetStateProperty.resolveWith<IconThemeData>(
          (Set<WidgetState> states) {
            return IconThemeData(
              color: states.contains(WidgetState.selected)
                  ? AppColors.onAccent
                  : AppColors.muted,
              size: 23,
            );
          },
        ),
      ),
      snackBarTheme: const SnackBarThemeData(
        backgroundColor: AppColors.surfaceRaised,
        contentTextStyle: TextStyle(color: AppColors.text, fontSize: 14),
        behavior: SnackBarBehavior.floating,
      ),
      tooltipTheme: const TooltipThemeData(
        decoration: BoxDecoration(
          color: AppColors.surfaceRaised,
          borderRadius: BorderRadius.all(Radius.circular(8)),
        ),
        textStyle: TextStyle(color: AppColors.text, fontSize: 12),
      ),
      progressIndicatorTheme: const ProgressIndicatorThemeData(
        color: AppColors.accent,
      ),
    );
  }
}
