// Review queue models (TODO T-H.23). Platform-free, like
// run_models.dart: these types and the grouping logic run
// in plain Dart tests with no browser, no server, and no IO.
//
// One QueueItem is one pull request in the owner's review
// queue, folded server-side from the pending webhook
// records and the diff runs for that pull request
// (internal/queue on the Go side). The server ranks the
// items; the client renders them in the order received and
// only groups them under band headings.

/// The ranking rule, word for word the sentence the Go
/// sort documents (internal/queue RankingRuleText) and the
/// sentence the queue endpoint returns. The screen prefers
/// the server's copy; this constant is the fallback and the
/// text the widget tests pin.
const String kQueueRankingRule =
    'Fixes that landed and are waiting for a re-check come first, then reviews waiting to start, then findings carrying critical or high defects, then other findings, then reviews still running, then clean pull requests. Inside each group, the oldest comes first.';

/// Queue states, mirroring the Go constants.
const String kQueueStateWaiting = 'waiting';
const String kQueueStateRunning = 'running';
const String kQueueStateFixesLanded = 'fixes_landed';
const String kQueueStateNeedsFixes = 'needs_fixes';
const String kQueueStateClean = 'clean';

class QueueItem {
  const QueueItem({
    required this.repoKey,
    required this.number,
    required this.title,
    required this.author,
    required this.headSha,
    required this.receivedAt,
    required this.state,
    required this.nextAction,
    required this.ballWith,
    required this.band,
    required this.stale,
    required this.staleReason,
    required this.runId,
    required this.pendingId,
    required this.seen,
  });

  factory QueueItem.fromJson(Map<String, dynamic> json) {
    return QueueItem(
      repoKey: _asString(json['repo_key']),
      number: _asInt(json['number']),
      title: _asString(json['title']),
      author: _asString(json['author']),
      headSha: _asString(json['head_sha']),
      receivedAt: DateTime.tryParse(_asString(json['received_at'])) ??
          DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
      state: _asString(json['state']),
      nextAction: _asString(json['next_action']),
      ballWith: _asString(json['ball_with']),
      band: _asInt(json['band']),
      stale: json['stale'] == true,
      staleReason: _asString(json['stale_reason']),
      runId: _asString(json['run_id']),
      pendingId: _asString(json['pending_id']),
      seen: json['seen'] == true,
    );
  }

  final String repoKey;
  final int number;
  final String title;
  final String author;
  final String headSha;
  final DateTime receivedAt;
  final String state;
  final String nextAction;
  final String ballWith;
  final int band;
  final bool stale;
  final String staleReason;
  final String runId;
  final String pendingId;
  final bool seen;

  /// Repository name without its owner, for the card's
  /// headline.
  String get repoShort {
    final slash = repoKey.indexOf('/');
    return slash < 0 ? repoKey : repoKey.substring(slash + 1);
  }

  /// The pull request on GitHub. The queue never merges,
  /// closes, or comments from here; this link is for the
  /// owner's own browser.
  String get githubUrl => 'https://github.com/$repoKey/pull/$number';

  /// Short state words for the chip.
  String get stateLabel {
    switch (state) {
      case kQueueStateWaiting:
        return 'Waiting';
      case kQueueStateRunning:
        return 'Running';
      case kQueueStateFixesLanded:
        return 'Fixes landed';
      case kQueueStateNeedsFixes:
        return 'Needs fixes';
      case kQueueStateClean:
        return 'Clean';
      default:
        return state;
    }
  }

  /// Whose move it is, in the owner's words.
  String get ballText {
    switch (ballWith) {
      case 'owner':
        return 'Your move';
      case 'author':
        return "Author's move";
      case 'critic':
        return 'Critic is working';
      default:
        return ballWith;
    }
  }

  bool get canStart => state == kQueueStateWaiting && pendingId.isNotEmpty;
  bool get canRecheck =>
      state == kQueueStateFixesLanded && pendingId.isNotEmpty;
  bool get canOpenRun => runId.isNotEmpty;
  bool get canMarkSeen => !seen && runId.isNotEmpty;
}

/// One GET /api/queue answer: the ranked items, the stale
/// threshold the server used, and the ranking rule sentence.
class QueueSnapshot {
  const QueueSnapshot({
    required this.items,
    required this.staleDays,
    required this.rule,
    required this.generatedAt,
  });

  factory QueueSnapshot.fromJson(Map<String, dynamic> json) {
    final rawItems = json['items'];
    final items = <QueueItem>[];
    if (rawItems is List) {
      for (final raw in rawItems) {
        if (raw is Map<String, dynamic>) {
          items.add(QueueItem.fromJson(raw));
        }
      }
    }
    return QueueSnapshot(
      items: items,
      staleDays: _asInt(json['stale_days']),
      rule: _asString(json['rule']),
      generatedAt: DateTime.tryParse(_asString(json['generated_at'])) ??
          DateTime.fromMillisecondsSinceEpoch(0, isUtc: true),
    );
  }

  final List<QueueItem> items;
  final int staleDays;
  final String rule;
  final DateTime generatedAt;
}

/// One band heading with its cards, in page order.
class QueueBandGroup {
  const QueueBandGroup({required this.heading, required this.items});

  final String heading;
  final List<QueueItem> items;
}

/// Band heading for a rank band, the plain words the spec
/// fixes: the owner's action bands first, then the author's,
/// then the running reviews, then the clean ones.
String queueBandHeading(int band) {
  switch (band) {
    case 0:
    case 1:
      return 'Needs your action';
    case 2:
    case 3:
      return 'Waiting on authors';
    case 4:
      return 'Running';
    case 5:
      return 'Clean';
    default:
      return 'Other';
  }
}

/// Groups ranked items under their band headings, keeping
/// the server's order inside each group. Adjacent bands
/// that share a heading (0 and 1, 2 and 3) land in one
/// group.
List<QueueBandGroup> groupQueueItems(List<QueueItem> items) {
  final groups = <QueueBandGroup>[];
  for (final item in items) {
    final heading = queueBandHeading(item.band);
    if (groups.isNotEmpty && groups.last.heading == heading) {
      groups.last.items.add(item);
    } else {
      groups.add(QueueBandGroup(heading: heading, items: [item]));
    }
  }
  return groups;
}

/// Queue age in plain words: "3 days waiting", "5 hours
/// waiting", "waiting under an hour". Whole units only; a
/// clock reading earlier than the stamp (clock skew between
/// devices) reads as under an hour, never negative.
String queueAgeText(DateTime now, DateTime receivedAt) {
  final age = now.difference(receivedAt);
  if (age.inMinutes < 60) {
    return 'waiting under an hour';
  }
  if (age.inHours < 24) {
    return '${age.inHours} ${age.inHours == 1 ? 'hour' : 'hours'} waiting';
  }
  return '${age.inDays} ${age.inDays == 1 ? 'day' : 'days'} waiting';
}

String _asString(Object? value) => value is String ? value : '';

int _asInt(Object? value) {
  if (value is int) return value;
  if (value is num) return value.toInt();
  return 0;
}
