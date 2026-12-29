// Dashboard result email recipients: part of the dashboard library
// (modularity lane, Lane 8, Critic 8, record 65). The
// State class stays whole in dashboard_screen.dart; its
// feature method groups live here as extensions in the
// same library.
part of '../dashboard_screen.dart';

mixin _DashboardRecipients on State<DashboardScreen> {
  final TextEditingController _resultRecipientsController =
      TextEditingController();

  ResultEmailRecipients? _resultRecipients;

  bool _resultRecipientsSaving = false;

  // Success note only; a failed save pops up in an error box.
  String? _resultRecipientsMessage;

  bool get _privileged;

  // Reads the extra results email recipients for the
  // settings card, under the same privileged gate as the
  // judge route read, and seeds the text field from the
  // stored list.
  Future<void> _refreshResultRecipients() async {
    if (!_privileged && !isPrivilegedRole(widget.profile.role)) {
      return;
    }
    try {
      final ResultEmailRecipients settings =
          await widget.dashboardApi.fetchResultEmailRecipients();
      if (mounted) {
        setState(() {
          _resultRecipients = settings;
          _resultRecipientsController.text = formatRecipientList(
            settings.recipients,
          );
        });
      }
    } catch (_) {
      // A failed read leaves the block on its checking line;
      // the save door reports its own errors when used.
    }
  }

  // Saves the extra results email recipients from the text
  // field. The server validates every address and refuses
  // plainly on a bad one; that refusal is the message shown.
  Future<void> _saveResultRecipients() async {
    if (_resultRecipientsSaving) {
      return;
    }
    setState(() {
      _resultRecipientsSaving = true;
      _resultRecipientsMessage = null;
    });
    try {
      final ResultEmailRecipients settings = await widget.dashboardApi
          .saveResultEmailRecipients(
            parseRecipientList(_resultRecipientsController.text),
          );
      if (mounted) {
        setState(() {
          _resultRecipients = settings;
          _resultRecipientsController.text = formatRecipientList(
            settings.recipients,
          );
          _resultRecipientsMessage = settings.recipients.isEmpty
              ? 'Copies off. Results go to the run owner only.'
              : 'Copies saved. New finished runs email these addresses too.';
        });
      }
    } catch (e) {
      if (mounted) {
        showErrorPopup(context, 'Could not save the copies list: $e');
      }
    } finally {
      if (mounted) {
        setState(() => _resultRecipientsSaving = false);
      }
    }
  }

  // The results email copies block: the stored list of
  // extra addresses that receive the same results email as
  // the run owner, edited as one comma separated field. It
  // sits under the judge route switch in the admin's
  // settings card; the server validates and stores the list,
  // and reads it fresh at every send.
  Widget _buildResultRecipientsBlock() {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: <Widget>[
        Text(
          'Results email copies',
          style: Theme.of(context).textTheme.labelLarge,
        ),
        const SizedBox(height: 6),
        const Text(
          'Extra addresses that also receive every run results email, on top of the run owner. One send each, after the owner. Leave empty for owner only.',
          style: TextStyle(color: AppColors.muted, fontSize: 13, height: 1.5),
        ),
        const SizedBox(height: 10),
        Text(
          resultEmailRecipientsStatus(_resultRecipients?.recipients),
          style: const TextStyle(color: AppColors.muted, fontSize: 13),
        ),
        const SizedBox(height: 10),
        TextField(
          controller: _resultRecipientsController,
          enabled: !_resultRecipientsSaving,
          keyboardType: TextInputType.emailAddress,
          decoration: const InputDecoration(
            hintText: 'name@example.com, other@example.com',
            border: OutlineInputBorder(),
            isDense: true,
          ),
        ),
        const SizedBox(height: 10),
        OutlinedButton(
          onPressed: _resultRecipientsSaving ? null : _saveResultRecipients,
          child: Text(_resultRecipientsSaving ? 'Saving' : 'Save copies list'),
        ),
      ],
    );
  }
}
