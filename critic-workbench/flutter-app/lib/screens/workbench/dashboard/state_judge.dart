// Dashboard judge route: part of the dashboard library
// (modularity lane, Lane 8, Critic 8, record 65). The
// State class stays whole in dashboard_screen.dart; its
// feature method groups live here as extensions in the
// same library.
part of '../dashboard_screen.dart';

mixin _DashboardJudge on State<DashboardScreen> {
  JudgeRouteSettings? _judgeRoute;

  bool _judgeRouteLoadFailed = false;

  bool _judgeRouteSaving = false;

  // Success note only; a failed switch move pops up in an
  // error box.
  String? _judgeRouteMessage;

  bool get _privileged;

  // Reads the judge route switch state for the settings
  // card. Only a privileged session can read it (the server
  // refuses everyone else), so a member session skips the
  // call entirely instead of collecting a refusal. A failed
  // read keeps the last known state and only flags the block
  // when nothing was ever loaded.
  Future<void> _refreshJudgeRoute() async {
    if (!_privileged && !isPrivilegedRole(widget.profile.role)) {
      return;
    }
    try {
      final JudgeRouteSettings settings =
          await widget.dashboardApi.fetchJudgeRoute();
      if (mounted) {
        setState(() {
          _judgeRoute = settings;
          _judgeRouteLoadFailed = false;
        });
      }
    } catch (_) {
      if (mounted) {
        setState(() => _judgeRouteLoadFailed = _judgeRoute == null);
      }
    }
  }

  // Moves the judge route switch. The save is one tap on a
  // position row: the server validates and stores it, and
  // the next run started anywhere on this workbench judges
  // through the new position.
  Future<void> _setJudgeRoute(String route) async {
    if (_judgeRouteSaving || route == _judgeRoute?.route) {
      return;
    }
    setState(() {
      _judgeRouteSaving = true;
      _judgeRouteMessage = null;
    });
    try {
      final JudgeRouteSettings settings =
          await widget.dashboardApi.saveJudgeRoute(route);
      if (mounted) {
        setState(() {
          _judgeRoute = settings;
          _judgeRouteLoadFailed = false;
          _judgeRouteMessage =
              'Judge route set to ${judgeRouteLabel(settings.route)}. New runs judge through it.';
        });
      }
    } catch (e) {
      if (mounted) {
        showErrorPopup(context, 'Could not move the switch: $e');
      }
    } finally {
      if (mounted) {
        setState(() => _judgeRouteSaving = false);
      }
    }
  }

  // The judge route switch block: three position rows, the
  // current one marked, one tap moves the switch. It sits in
  // the admin's settings card under the account's own model
  // provider row, because the two are easy to confuse: that
  // row is one account's choice, this switch is the server
  // route every server-default account rides.
  Widget _buildJudgeRouteBlock() {
    final JudgeRouteSettings? settings = _judgeRoute;
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Text(
          'Server judge route',
          style: Theme.of(context).textTheme.labelLarge,
        ),
        const SizedBox(height: 6),
        const Text(
          'Which route the critics judge through for every account on the server default. One tap moves it; the next run started uses the new route.',
          style: TextStyle(color: AppColors.muted, fontSize: 13, height: 1.5),
        ),
        const SizedBox(height: 10),
        if (settings == null)
          Text(
            _judgeRouteLoadFailed
                ? 'Status: could not be checked'
                : 'Status: checking',
            style: const TextStyle(color: AppColors.muted, fontSize: 13),
          )
        else
          for (final ({String value, String label, String note}) choice
              in kJudgeRouteChoices)
            _buildJudgeRouteRow(choice, settings),
      ],
    );
  }

  Widget _buildJudgeRouteRow(
    ({String value, String label, String note}) choice,
    JudgeRouteSettings settings,
  ) {
    final bool selected = settings.route == choice.value;
    final JudgeRouteOption? option = settings.optionFor(choice.value);
    return Material(
      color: Colors.transparent,
      child: InkWell(
        onTap: _judgeRouteSaving ? null : () => _setJudgeRoute(choice.value),
        borderRadius: BorderRadius.circular(AppGeometry.panelRadius),
        child: Padding(
          padding: const EdgeInsets.symmetric(vertical: 7),
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Icon(
                selected
                    ? Icons.radio_button_checked
                    : Icons.radio_button_unchecked,
                color: selected ? AppColors.accentText : AppColors.muted,
                size: 20,
              ),
              const SizedBox(width: 11),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      choice.label,
                      style: TextStyle(
                        color: AppColors.text,
                        fontSize: 14,
                        fontWeight:
                            selected ? FontWeight.w700 : FontWeight.w600,
                      ),
                    ),
                    const SizedBox(height: 3),
                    Text(
                      choice.note,
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 12.5,
                        height: 1.4,
                      ),
                    ),
                    const SizedBox(height: 3),
                    Text(
                      judgeRouteOptionStatus(option, choice.value),
                      style: const TextStyle(
                        color: AppColors.muted,
                        fontSize: 12.5,
                        height: 1.4,
                      ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
