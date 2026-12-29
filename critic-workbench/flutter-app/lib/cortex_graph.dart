import 'dart:async';
import 'dart:convert';
import 'dart:math' as math;
import 'dart:typed_data';
import 'dart:ui' as ui;

import 'package:flutter/material.dart';
import 'package:http/http.dart' as http;

import 'api/api_client.dart';
import 'api/token_store.dart';
import 'theme/app_theme.dart';
import 'widgets/app_card.dart';
import 'widgets/app_popup.dart';
import 'widgets/status_chip.dart';

part 'cortex_graph/model.dart';
part 'cortex_graph/layout.dart';
part 'cortex_graph/view.dart';
part 'cortex_graph/painter.dart';

// Brain map for the Cortex tab: the Liquid Candy Brain (concept 51).
// The map is multi-contributor: every person in the graph
// gets a profile hub, drawn with their photo when they put one up and
// their initials when they did not. Every node is a liquid ball: a
// blob whose rim is modulated by layered sine waves with a per-node
// phase, animated on a steady ticker so the balls slowly push out from
// the center and relax, living and breathing, never perfect circles.
// Every connection is a bent quadratic curve; there are no straight
// segments anywhere in the drawing. Layout stays deterministic: the
// same graph always produces the same picture, only the breathing
// moves. It follows the CortexApi pattern (same-origin URIs, bearer
// token from the TokenStore) so it behaves like the search surface.

// Candy palette for this view (concept 51): dark purple stage,
// candy pink, cyan, and yellow glossy nodes on plum panels. The app
// theme (theme/app_theme.dart) carries the same candy family, and
// the stage gradient opens on the app background color itself, so
// the canvas reads as one piece with the page around it.
abstract final class _Candy {
  static const Color stage = Color(0xFF1B1035);
  static const Color stageDeep = Color(0xFF120826);
  static const Color stageGlow = Color(0xFF2E1860);
  static const Color panel = Color(0xFF241243);
  static const Color pink = Color(0xFFFF5DA2);
  static const Color cyan = Color(0xFF29D3EE);
  static const Color yellow = Color(0xFFFFD23F);
  static const Color textLav = Color(0xFFD9D2FF);
  static const Color mutedLav = Color(0xFFAFA3E8);
  static const Color filament = Color(0xFFFFF3FA);
  static const Color inkDark = Color(0xFF2A0A1E);
  static const Color labelStroke = Color(0xD6120826);

  // Trust colors, matching the concept 51 legend. Plain words for the
  // states live in _GraphTrust below; these are only how they look.
  static const Color trustVerified = Color(0xFF34D399);
  static const Color trustProven = Color(0xFF38BDF8);
  static const Color trustUnverified = Color(0xFFF5B841);
  static const Color trustAi = Color(0xFFE879F9);
}
