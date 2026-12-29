import 'package:flutter/material.dart';

import '../theme/app_theme.dart';

// Inputs are styled locally because form readability matters more than the
// framework default: 16 pixel text prevents mobile zoom and the tall field
// gives every control a reliable touch target.
abstract final class AppInput {
  static InputDecoration decoration({
    required String label,
    String? hint,
    IconData? icon,
    Widget? suffixIcon,
  }) {
    return InputDecoration(
      labelText: label,
      hintText: hint,
      prefixIcon: icon == null ? null : Icon(icon, color: AppColors.muted),
      suffixIcon: suffixIcon,
      filled: true,
      fillColor: AppColors.surfaceRaised,
      contentPadding: const EdgeInsets.symmetric(horizontal: 18, vertical: 17),
      labelStyle: const TextStyle(color: AppColors.muted, fontSize: 14),
      hintStyle: const TextStyle(color: AppColors.faint, fontSize: 16),
      floatingLabelStyle: const TextStyle(
        color: AppColors.text,
        fontSize: 13,
        fontWeight: FontWeight.w700,
      ),
      border: _border(AppColors.border),
      enabledBorder: _border(AppColors.border),
      focusedBorder: _border(AppColors.accent),
      errorBorder: _border(AppColors.danger),
      focusedErrorBorder: _border(AppColors.danger),
      errorStyle: const TextStyle(color: AppColors.danger, fontSize: 12),
    );
  }

  static OutlineInputBorder _border(Color color) {
    return OutlineInputBorder(
      borderRadius: BorderRadius.circular(AppGeometry.inputRadius),
      borderSide: BorderSide(color: color, width: 2),
    );
  }
}
