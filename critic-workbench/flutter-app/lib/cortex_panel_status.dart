import 'package:flutter/material.dart';

import 'api/api_client.dart';
import 'api/token_store.dart';
import 'cortex_search.dart';
import 'theme/app_theme.dart';
import 'widgets/status_chip.dart';

// Small header chip that reports whether the critic panel is configured
// (an API key is set on the server) from GET /api/panel/status. It checks
// once when the shell loads, and a tap checks again. A failed check is
// shown as unknown, never guessed as live or offline.
class PanelStatusChip extends StatefulWidget {
  const PanelStatusChip({super.key, required this.tokenStore});

  final TokenStore tokenStore;

  @override
  State<PanelStatusChip> createState() => _PanelStatusChipState();
}

class _PanelStatusChipState extends State<PanelStatusChip> {
  late final CortexApi _api = CortexApi(widget.tokenStore);
  PanelStatus? _status;
  bool _loading = true;
  bool _failed = false;

  @override
  void initState() {
    super.initState();
    _load();
  }

  Future<void> _load() async {
    if (mounted) {
      setState(() {
        _loading = true;
        _failed = false;
      });
    }
    try {
      final PanelStatus status = await _api.panelStatus();
      if (mounted) {
        setState(() {
          _status = status;
          _failed = false;
        });
      }
    } on ApiException {
      if (mounted) {
        setState(() => _failed = true);
      }
    } catch (_) {
      if (mounted) {
        setState(() => _failed = true);
      }
    } finally {
      if (mounted) {
        setState(() => _loading = false);
      }
    }
  }

  @override
  Widget build(BuildContext context) {
    final PanelStatus? status = _status;
    final String label;
    final Color color;
    final Color backgroundColor;
    final IconData icon;
    final String tooltip;
    if (_loading && status == null) {
      label = 'Panel: checking';
      color = AppColors.muted;
      backgroundColor = AppColors.surfaceRaised;
      icon = Icons.schedule_outlined;
      tooltip = 'Checking whether the critic panel is configured.';
    } else if (_failed || status == null) {
      label = 'Panel: unknown';
      color = AppColors.muted;
      backgroundColor = AppColors.surfaceRaised;
      icon = Icons.help_outline;
      tooltip = 'Panel status could not be loaded. Tap to check again.';
    } else if (status.configured) {
      label = 'Panel: live';
      color = AppColors.success;
      backgroundColor = AppColors.successSoft;
      icon = Icons.bolt_outlined;
      tooltip = status.model.isEmpty
          ? 'The critic panel is configured.'
          : 'Panel model: ${status.model}. Tap to check again.';
    } else {
      label = 'Panel: offline (no key)';
      color = AppColors.warn;
      backgroundColor = AppColors.warnSoft;
      icon = Icons.cloud_off_outlined;
      tooltip = 'The critic panel has no API key configured on the server.';
    }
    return Tooltip(
      message: tooltip,
      child: Material(
        color: Colors.transparent,
        child: InkWell(
          onTap: _loading ? null : _load,
          borderRadius: BorderRadius.circular(AppGeometry.pillRadius),
          child: Padding(
            padding: const EdgeInsets.symmetric(vertical: 10),
            child: StatusChip(
              label: label,
              color: color,
              backgroundColor: backgroundColor,
              icon: icon,
            ),
          ),
        ),
      ),
    );
  }
}
