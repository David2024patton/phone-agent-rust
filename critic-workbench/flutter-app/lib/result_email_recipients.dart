// Extra recipients for run results emails, behind GET and
// PUT /api/admin/result-email-recipients (admin only). This
// lives in its own library, apart from the dashboard screen
// that renders it, for the same reason judge_route.dart
// does: the screen file pulls in web-only code a VM test
// can never load, and the contract here (response keys, the
// list parsing, the status wording) deserves tests against
// the real code.
//
// The run owner's email always gets the results email. This
// list names extra addresses that receive the same email as
// a copy, each in its own send, after the owner's.

// The stored extra recipients list, as the read door
// reports it.
class ResultEmailRecipients {
  const ResultEmailRecipients(this.recipients);

  final List<String> recipients;

  factory ResultEmailRecipients.fromJson(Map<String, dynamic> json) {
    final Object? raw = json['recipients'];
    if (raw is List) {
      return ResultEmailRecipients(
        raw.whereType<String>().toList(growable: false),
      );
    }
    return const ResultEmailRecipients(<String>[]);
  }
}

// parseRecipientList turns the settings card's text field
// into the list the save door expects: entries split on
// commas, semicolons, and line breaks, trimmed, with
// empties dropped. Address validation is the server's job;
// this only shapes the text.
List<String> parseRecipientList(String text) {
  return text
      .split(RegExp(r'[,;\n]'))
      .map((String part) => part.trim())
      .where((String part) => part.isNotEmpty)
      .toList(growable: false);
}

// formatRecipientList renders a stored list back into the
// text field's shape.
String formatRecipientList(List<String> recipients) {
  return recipients.join(', ');
}

// resultEmailRecipientsStatus is the block's one-line
// summary of where copies go today.
String resultEmailRecipientsStatus(List<String>? recipients) {
  if (recipients == null) {
    return 'Status: checking';
  }
  if (recipients.isEmpty) {
    return 'No copies are sent. Results go to the run owner only.';
  }
  return 'Copies go to: ${formatRecipientList(recipients)}';
}
