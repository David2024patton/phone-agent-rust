// Run models: the plain data shapes the runs API returns, with
// their tolerant JSON parsing. This library is platform-free (no
// dart:html, no HTTP) so VM tests can build and check run records
// directly; the HTTP client that fetches them lives in
// runs_api.dart, which re-exports these shapes so existing imports
// keep working.

// One critic's recorded stage inside a run, as the server
// reports it: the status vocabulary is the server's (waiting,
// running, done, failed) and percent is the share of the run's
// sections that critic has finished. The views render this
// exactly as recorded; nothing here is animated or estimated.
class RunCriticState {
  const RunCriticState({
    required this.id,
    required this.status,
    required this.percent,
    this.unit = '',
    this.startedAt,
  });

  final int id;
  final String status;
  final int percent;

  // The (section, pass) unit the critic is judging while
  // running, in the server's plain shape ("section 3, pass
  // claims"). The server records it on the run's critic
  // state alongside the percent (progress honesty, Critic 1
  // fix) and this model used to drop it in parsing, so the
  // run page could not say which critic was judging what,
  // only that one was at some percent. Empty unless the
  // critic is running.
  final String unit;

  // When the critic's in-flight call started, as the
  // server records it. Null unless the critic is running.
  final DateTime? startedAt;

  bool get isDone => status.trim().toLowerCase() == 'done';
  bool get isFailed => status.trim().toLowerCase() == 'failed';
  bool get isRunning => status.trim().toLowerCase() == 'running';

  // Plain word for the state, for the bar's label.
  String get label {
    if (isDone) return 'Done';
    if (isFailed) return 'Failed';
    if (isRunning) return 'Reviewing';
    return 'Waiting';
  }

  // The live activity line for a running critic's bar:
  // the unit in flight and the clock time its call
  // started, so a slow local panel (whose critics judge
  // one at a time) reads as one named critic on one named
  // unit since a named time, never as an anonymous bar.
  // Empty when the critic is not running or the server
  // recorded no unit for it.
  String get activityLine {
    if (!isRunning || unit.trim().isEmpty) {
      return '';
    }
    final DateTime? t = startedAt;
    if (t == null) {
      return unit;
    }
    final DateTime local = t.toLocal();
    final String h = local.hour.toString().padLeft(2, '0');
    final String m = local.minute.toString().padLeft(2, '0');
    final String s = local.second.toString().padLeft(2, '0');
    return '$unit (since $h:$m:$s)';
  }

  factory RunCriticState.fromJson(Map<String, dynamic> json) {
    return RunCriticState(
      id: _intValue(json, 'id'),
      status: _stringValue(json, 'status'),
      percent: _intValue(json, 'percent'),
      unit: _stringValue(json, 'unit'),
      startedAt: _dateValue(json, 'started_at') ??
          _dateValue(json, 'startedAt'),
    );
  }
}

// One pipeline stage on a run's stage board, as the server records
// it (T-H.21): the id is from the board's closed set (intake, fetch,
// flatten, route, scripts, panel, evidence, verdict, crosscheck,
// file_email), the status vocabulary is waiting, running, done,
// failed, skipped, and detail is one plain line the server wrote
// when the stage last moved. Runs recorded before the board existed
// carry no stages at all; the board derives a fallback from the
// run's other fields for those.
class RunStageState {
  const RunStageState({
    required this.id,
    required this.status,
    required this.detail,
    this.updatedAt,
  });

  final String id;
  final String status;
  final String detail;
  final DateTime? updatedAt;

  String get statusKey => status.trim().toLowerCase();
  bool get isDone => statusKey == 'done';
  bool get isFailed => statusKey == 'failed';
  bool get isRunning => statusKey == 'running';
  bool get isSkipped => statusKey == 'skipped';

  factory RunStageState.fromJson(Map<String, dynamic> json) {
    return RunStageState(
      id: _stringValue(json, 'id'),
      status: _stringValue(json, 'status'),
      detail: _stringValue(json, 'detail'),
      updatedAt: _dateValue(json, 'updated_at') ??
          _dateValue(json, 'updatedAt'),
    );
  }
}

// One row of a run's route inventory: a language or a file kind and
// how many of the run's files the router counted under it.
class RunRouteCount {
  const RunRouteCount({required this.key, required this.files});

  final String key;
  final int files;

  factory RunRouteCount.fromJson(Map<String, dynamic> json) {
    return RunRouteCount(
      key: _stringValue(json, 'key'),
      files: _intValue(json, 'files'),
    );
  }
}

// The route stage's inventory for one run (T-H.21): how many files
// the router saw, split by language and by kind. Null on runs the
// router never touched (text runs, and anything recorded before
// routing landed).
class RunRouteInventory {
  const RunRouteInventory({
    required this.totalFiles,
    required this.byLanguage,
    required this.byKind,
  });

  final int totalFiles;
  final List<RunRouteCount> byLanguage;
  final List<RunRouteCount> byKind;

  factory RunRouteInventory.fromJson(Map<String, dynamic> json) {
    final Object? rawLanguages =
        json['by_language'];
    final Object? rawKinds = json['by_kind'];
    return RunRouteInventory(
      totalFiles: _intFromKeys(
        json,
        const <String>['total_files', 'TotalFiles', 'totalFiles'],
      ),
      byLanguage: rawLanguages is List<dynamic>
          ? rawLanguages
              .whereType<Map<String, dynamic>>()
              .map(RunRouteCount.fromJson)
              .toList(growable: false)
          : const <RunRouteCount>[],
      byKind: rawKinds is List<dynamic>
          ? rawKinds
              .whereType<Map<String, dynamic>>()
              .map(RunRouteCount.fromJson)
              .toList(growable: false)
          : const <RunRouteCount>[],
    );
  }
}

class RunFinding {
  const RunFinding({
    required this.severity,
    required this.lens,
    required this.claim,
    required this.evidence,
    required this.confidence,
    this.category = '',
    this.checklistId = '',
    this.location = '',
  });

  final String severity;
  final String lens;
  final String claim;
  final String evidence;

  // Panel confidence is reported on a 1 to 10 scale.
  final double confidence;

  // Report category from the closed set the panel files findings
  // under (claims, code, security, compliance, prompt-injection, ux,
  // visual, growth). Empty for findings recorded before categories
  // landed; the detail view falls back to lens grouping for those.
  final String category;

  // Critic rulebook checklist item this finding cites, when it
  // answers a specific item. Empty when it cites none.
  final String checklistId;

  // Where in the source this finding points: the store records it
  // in the File field (a file name for repo runs, a section name
  // for documents). Empty when the store recorded none.
  final String location;

  factory RunFinding.fromJson(Map<String, dynamic> json) {
    return RunFinding(
      severity: _stringValue(json, 'severity'),
      lens: _stringValue(json, 'lens'),
      // The store names the headline Title; claim and Claim are
      // accepted first so a payload that grows a real claim field
      // wins over the stored title.
      claim: _firstString(json, const <String>['claim', 'Claim', 'Title']),
      evidence: _stringValue(json, 'evidence'),
      confidence: _confidenceValue(json),
      category: _stringValue(json, 'category'),
      checklistId:
          _stringValue(json, 'checklist_id'),
      location: _stringValue(json, 'file'),
    );
  }
}

// One grouped finding: the server folds every raw finding that
// raises the same claim (same checklist item, same words) into a
// single group, so the report reads as claims a person can scan
// instead of one card per critic per near-duplicate. The band
// vocabulary is the server's: unanimous (all five critics),
// majority (three or four), lone-wolf (one or two).
class FindingGroup {
  const FindingGroup({
    required this.claim,
    required this.category,
    required this.severity,
    required this.confidence,
    required this.critics,
    required this.criticIds,
    required this.band,
    this.checklistId = '',
    this.evidence = '',
    this.rawEvidence = '',
    this.location = '',
    this.instances = 0,
  });

  // The group's plain-language claim headline. Never empty in a
  // server-built group.
  final String claim;

  // Report category from the closed set (claims, code, security,
  // compliance, prompt-injection, ux, visual, growth). May be
  // empty for groups folded from legacy findings.
  final String category;

  // Worst severity among the folded findings, normalized lowercase
  // by the server (critical, high, medium, low). Legacy data can
  // still carry mixed case, so readers normalize before counting.
  final String severity;

  // Highest confidence in the group, on the panel's 1 to 10 scale.
  final int confidence;

  // Distinct critics who raised this claim, 1 to 5.
  final int critics;

  // The ids of those critics.
  final List<int> criticIds;

  // Agreement band: unanimous, majority, or lone-wolf.
  final String band;

  // Critic rulebook checklist item the group answers, when it
  // cites one. Empty when it cites none.
  final String checklistId;

  // Representative evidence quote from the folded findings, with
  // markup already stripped server-side.
  final String evidence;

  // Verbatim evidence quote before server-side markup stripping, used
  // for the expandable Proof code block when markup/code is present.
  final String rawEvidence;

  // Where in the source the claim points, when recorded.
  final String location;

  // Raw findings folded into this group; always at least the
  // critic count, higher when one critic raised the claim more
  // than once.
  final int instances;

  // The severity with case and padding removed, for counting and
  // comparison: legacy payloads mix cases for the same severity.
  String get severityKey => severity.trim().toLowerCase();

  factory FindingGroup.fromJson(Map<String, dynamic> json) {
    return FindingGroup(
      claim: _stringValue(json, 'claim'),
      category: _stringValue(json, 'category'),
      severity: _stringValue(json, 'severity'),
      confidence: _intValue(json, 'confidence'),
      critics: _intValue(json, 'critics'),
      criticIds: _intListValue(
        json,
        const <String>['CriticIDs', 'criticIDs', 'criticIds', 'critic_ids'],
      ),
      band: _stringValue(json, 'band'),
      checklistId:
          _stringValue(json, 'checklistId'),
      evidence: _stringValue(json, 'evidence'),
      rawEvidence: _stringValue(json, 'raw_evidence'),
      location: _stringValue(json, 'location'),
      instances: _intValue(json, 'instances'),
    );
  }
}

// The consensus shape of a grouped report, computed only from what
// the server returned: how many claims survived grouping, how many
// of them more than one critic raised, and how the claims spread
// across severities. Severity keys are normalized lowercase so
// mixed-case legacy severities count as one severity, never two.
class GroupConsensus {
  const GroupConsensus({
    required this.totalClaims,
    required this.agreedClaims,
    required this.severityCounts,
  });

  final int totalClaims;
  final int agreedClaims;
  final Map<String, int> severityCounts;
}

GroupConsensus summarizeGroups(List<FindingGroup> groups) {
  final Map<String, int> bySeverity = <String, int>{};
  int agreed = 0;
  for (final FindingGroup group in groups) {
    final String severity =
        group.severityKey.isEmpty ? 'unspecified' : group.severityKey;
    bySeverity[severity] = (bySeverity[severity] ?? 0) + 1;
    if (group.critics >= 2) {
      agreed++;
    }
  }
  return GroupConsensus(
    totalClaims: groups.length,
    agreedClaims: agreed,
    severityCounts: bySeverity,
  );
}

// One captured viewport of a run's live walk: its name in the walker
// vocabulary (desktop, tablet, phone) and its pixel size.
class RunShot {
  const RunShot({required this.name, required this.width, required this.height});

  final String name;
  final int width;
  final int height;

  factory RunShot.fromJson(Map<String, dynamic> json) {
    return RunShot(
      name: _stringValue(json, 'name'),
      width: _intValue(json, 'width'),
      height: _intValue(json, 'height'),
    );
  }
}

// A run's live walk as the screenshots endpoint reports it. The
// status vocabulary is the server's: done (the page was captured),
// unavailable (a walk was attempted and failed), none (no walk was
// recorded for this run; text and repo runs always read none).
class RunWalk {
  const RunWalk({
    required this.status,
    required this.finalUrl,
    required this.pageTitle,
    required this.shots,
  });

  final String status;

  // Where the walker actually landed. For an unavailable walk this
  // is the attempted URL.
  final String finalUrl;
  final String pageTitle;
  final List<RunShot> shots;

  bool get isDone => status.trim().toLowerCase() == 'done';
  bool get isUnavailable => status.trim().toLowerCase() == 'unavailable';

  factory RunWalk.fromJson(Map<String, dynamic> json) {
    final Object? rawShots = json['shots'];
    return RunWalk(
      status: _stringValue(json, 'status'),
      finalUrl: _stringValue(json, 'final_url'),
      pageTitle: _stringValue(json, 'page_title'),
      shots: rawShots is List<dynamic>
          ? rawShots
              .whereType<Map<String, dynamic>>()
              .map(RunShot.fromJson)
              .toList(growable: false)
          : const <RunShot>[],
    );
  }
}

// Status helpers. The server owns the status vocabulary, so these match on
// substrings instead of one exact string per state.
String runStatusKey(String status) => status.trim().toLowerCase();

bool runStatusBlockedByKey(String status) =>
    runStatusKey(status).contains('no_key');

bool runStatusIsActive(String status) {
  final String key = runStatusKey(status);
  if (key.isEmpty || runStatusBlockedByKey(key)) {
    return false;
  }
  if (runStatusIsTerminal(key)) {
    return false;
  }
  const List<String> activeMarkers = <String>[
    'run',
    'queue',
    'pending',
    'process',
    'flatten',
    'ingest',
    'review',
    'analy',
    'staged',
    'created',
    'starting',
  ];
  return activeMarkers.any(key.contains);
}

bool runStatusIsTerminal(String status) {
  final String key = runStatusKey(status);
  return runStatusBlockedByKey(key) ||
      key.contains('complete') ||
      key.contains('done') ||
      key.contains('finish') ||
      key.contains('success') ||
      key.contains('passed') ||
      key.contains('fail') ||
      key.contains('error') ||
      key.contains('cancel');
}

bool runStatusIsFailed(String status) {
  final String key = runStatusKey(status);
  return key.contains('fail') || key.contains('error') || key.contains('cancel');
}

bool runStatusIsCompleted(String status) {
  final String key = runStatusKey(status);
  return key.contains('complete') ||
      key.contains('done') ||
      key.contains('finish') ||
      key.contains('success') ||
      key.contains('passed');
}

// Human label for a raw status value: "no_key" reads as "Panel offline"
// because that is the state the user actually needs to understand. Other
// values are prettified without inventing meaning.
String runStatusLabel(String status) {
  if (runStatusBlockedByKey(status)) {
    return 'Panel offline';
  }
  final String pretty = status
      .trim()
      .replaceAll('_', ' ')
      .replaceAll('-', ' ')
      .replaceAll(RegExp(r'\s+'), ' ');
  if (pretty.isEmpty) {
    return 'Unknown';
  }
  return pretty[0].toUpperCase() + pretty.substring(1);
}

class RunRiskFactor {
  const RunRiskFactor({
    required this.name,
    required this.weight,
    required this.detail,
  });

  final String name;
  final int weight;
  final String detail;

  factory RunRiskFactor.fromJson(Map<String, dynamic> json) {
    return RunRiskFactor(
      name: _stringValue(json, 'name'),
      weight: _intValue(json, 'weight'),
      detail: _stringValue(json, 'detail'),
    );
  }
}

class RunRiskLane {
  const RunRiskLane({
    required this.score,
    required this.band,
    required this.lane,
    required this.effectiveMode,
    this.adversarialVerify = false,
    this.overridden = false,
    this.overrideReason = '',
    this.surfaces = const <String>[],
    this.factors = const <RunRiskFactor>[],
    this.cohortMatched = false,
    this.shadow = true,
    this.rule = '',
  });

  final int score;
  final String band;
  final String lane;
  final String effectiveMode;
  final bool adversarialVerify;
  final bool overridden;
  final String overrideReason;
  final List<String> surfaces;
  final List<RunRiskFactor> factors;
  final bool cohortMatched;
  final bool shadow;
  final String rule;

  factory RunRiskLane.fromJson(Map<String, dynamic> json) {
    final Object? rawSurfaces = json['surfaces'];
    final Object? rawFactors = json['factors'];
    return RunRiskLane(
      score: _intValue(json, 'score'),
      band: _stringValue(json, 'band'),
      lane: _stringValue(json, 'lane'),
      effectiveMode:
          _stringValue(json, 'effective_mode'),
      adversarialVerify:
          (json['adversarial_verify']) == true,
      overridden: (json['overridden']) == true,
      overrideReason: _stringValue(
        json,
        'override_reason',
      ),
      surfaces: rawSurfaces is List<dynamic>
          ? rawSurfaces.whereType<String>().toList(growable: false)
          : const <String>[],
      factors: rawFactors is List<dynamic>
          ? rawFactors
              .whereType<Map<String, dynamic>>()
              .map(RunRiskFactor.fromJson)
              .toList(growable: false)
          : const <RunRiskFactor>[],
      cohortMatched: (json['cohort_matched']) == true,
      shadow: (json['shadow']) != false,
      rule: _stringValue(json, 'rule'),
    );
  }
}

class RunRecord {
  const RunRecord({
    required this.id,
    required this.status,
    required this.sourceType,
    required this.source,
    required this.createdAt,
    this.completedAt,
    this.durationSec = 0,
    this.mode = '',
    this.depth = '',
    this.rulebookHash = '',
    this.progress = 0,
    this.failureReason = '',
    this.critics = const <RunCriticState>[],
    this.stages = const <RunStageState>[],
    this.route,
    this.drops = 0,
    this.dropsRecorded = false,
    this.companionType = '',
    this.companionSource = '',
    this.diffPR = 0,
    this.diffBase = '',
    this.diffHead = '',
    this.diagram = '',
    this.verdict = '',
    this.verdictBasis = '',
    this.riskLane,
  });

  final String id;
  final String status;
  final String sourceType;
  final String source;
  final DateTime? createdAt;
  final DateTime? completedAt;
  final int durationSec;
  final String mode;
  final String depth;

  // Hash of the Critic rulebook bundle the panel judged this run
  // against. Empty for runs recorded before the rulebook landed.
  final String rulebookHash;

  // The run's recorded overall progress, 0 to 100, written by
  // the pipeline as stages complete.
  final int progress;

  // Plain-language reason the run failed, recorded by the
  // server when it failed. Empty on any run that did not fail.
  final String failureReason;

  // Per-critic recorded stage state (five entries on runs the
  // panel has touched). Empty on older runs; the views fall
  // back to the overall progress alone for those.
  final List<RunCriticState> critics;

  // The pipeline stages the server recorded for this run
  // (T-H.21's stage board). Empty on runs recorded before the
  // board existed; the board derives those runs' early stages
  // from progress and status instead.
  final List<RunStageState> stages;

  // The route stage's file inventory, when the router ran.
  final RunRouteInventory? route;

  // Findings the evidence gate dropped for this run, and whether
  // the server recorded a drops count at all: a recorded zero
  // ("the gate ran and dropped nothing") is a different fact from
  // no count on the record, and the stage board keeps them apart.
  final int drops;
  final bool dropsRecorded;

  // The companion half of a pair run (a second source the panel
  // cross-checks against the primary). Empty on single runs.
  final String companionType;
  final String companionSource;

  // The diff naming of a diff run (T-H.22): the pull request
  // number, or the base and head refs of a commit range. All
  // empty on an ordinary run.
  final int diffPR;
  final String diffBase;
  final String diffHead;
  final String diagram;

  // The verdict the server stored when the run completed
  // (verdict and verdict_basis on the wire, written by
  // store.SetRunVerdict): the ship word (SHIP, SHIP AFTER
  // FIXES, FIX FIRST, UNVERIFIED, NO VERDICT) and the sentence
  // that explains it. Both empty on runs that have not
  // completed and on records written before the verdict was
  // stored; the header shows the chip only when a word exists.
  final String verdict;
  final String verdictBasis;

  final RunRiskLane? riskLane;

  bool get hasCompanion =>
      companionType.trim().isNotEmpty || companionSource.trim().isNotEmpty;

  bool get isDiff =>
      diffPR > 0 || diffBase.trim().isNotEmpty || diffHead.trim().isNotEmpty;

  // The short label a diff run carries: "PR #7" for a pull
  // request run, "main..feature" for a range run.
  String get diffLabel {
    if (diffPR > 0) {
      return 'PR #$diffPR';
    }
    return '$diffBase..$diffHead';
  }

  factory RunRecord.fromJson(Map<String, dynamic> json) {
    final Object? rawCritics = json['critics'];
    final Object? rawStages = json['stages'];
    final Object? rawRoute = json['route'];
    final Object? rawDrops = json['drops'];
    return RunRecord(
      id: _stringValue(json, 'id'),
      status: _stringValue(json, 'status'),
      sourceType: _stringValue(json, 'source_type'),
      source: _stringValue(json, 'source'),
      createdAt: _dateValue(json, 'created_at'),
      completedAt: _dateValue(json, 'completed_at'),
      durationSec: _intValue(json, 'duration_sec'),
      mode: _stringValue(json, 'mode'),
      depth: _stringValue(json, 'depth'),
      rulebookHash:
          _stringValue(json, 'rulebook_hash'),
      progress: _intValue(json, 'progress'),
      failureReason:
          _stringValue(json, 'failure_reason'),
      critics: rawCritics is List<dynamic>
          ? rawCritics
              .whereType<Map<String, dynamic>>()
              .map(RunCriticState.fromJson)
              .toList(growable: false)
          : const <RunCriticState>[],
      stages: rawStages is List<dynamic>
          ? rawStages
              .whereType<Map<String, dynamic>>()
              .map(RunStageState.fromJson)
              .toList(growable: false)
          : const <RunStageState>[],
      route: rawRoute is Map<String, dynamic>
          ? RunRouteInventory.fromJson(rawRoute)
          : null,
      drops: _dropsValue(rawDrops),
      dropsRecorded: json.containsKey('drops') || json.containsKey('Drops'),
      companionType:
          _stringValue(json, 'companion_type'),
      companionSource:
          _stringValue(json, 'companion_source'),
      diffPR: _intValue(json, 'diff_pr'),
      diffBase: _stringValue(json, 'diff_base'),
      diffHead: _stringValue(json, 'diff_head'),
      diagram: _stringValue(json, 'diagram'),
      verdict: _stringValue(json, 'verdict'),
      verdictBasis: _stringValue(json, 'verdict_basis'),
      riskLane: (json['risk_lane']) is Map<String, dynamic>
          ? RunRiskLane.fromJson(
              (json['risk_lane']) as Map<String, dynamic>,
            )
          : null,
    );
  }
}

String _stringValue(
  Map<String, dynamic> json,
  String key) {
  final Object? value =
      json[key];
  return value is String ? value : '';
}

// The first non-empty string among the given keys, in order. Used
// where a value has moved names across payload versions (a finding
// headline is Title in the store, claim in newer payloads).
String _firstString(Map<String, dynamic> json, List<String> keys) {
  for (final String key in keys) {
    final Object? value = json[key];
    if (value is String && value.trim().isNotEmpty) {
      return value;
    }
  }
  return '';
}

// The int list under the first of the given keys that holds one.
// Accepts numeric entries and numeric strings; anything else is
// skipped rather than failing the whole payload.
List<int> _intListValue(Map<String, dynamic> json, List<String> keys) {
  for (final String key in keys) {
    final Object? value = json[key];
    if (value is List<dynamic>) {
      return value
          .map((Object? entry) {
            if (entry is num) {
              return entry.toInt();
            }
            if (entry is String) {
              return int.tryParse(entry);
            }
            return null;
          })
          .whereType<int>()
          .toList(growable: false);
    }
  }
  return const <int>[];
}

DateTime? _dateValue(
  Map<String, dynamic> json,
  String key) {
  final Object? value =
      json[key];
  return value is String ? DateTime.tryParse(value) : null;
}

int _intValue(
  Map<String, dynamic> json,
  String key) {
  final Object? value =
      json[key];
  if (value is num) {
    return value.toInt();
  }
  if (value is String) {
    return int.tryParse(value) ?? 0;
  }
  return 0;
}

double _confidenceValue(Map<String, dynamic> json) {
  final Object? value = json['confidence'];
  if (value is num) {
    return value.toDouble();
  }
  if (value is String) {
    return double.tryParse(value) ?? 0;
  }
  return 0;
}

// The first int found under any of the given keys. Used where a
// value's key spelling varies across payload versions and a single
// fallback key is not enough.
int _intFromKeys(Map<String, dynamic> json, List<String> keys) {
  for (final String key in keys) {
    final Object? value = json[key];
    if (value is num) {
      return value.toInt();
    }
    if (value is String) {
      final int? parsed = int.tryParse(value);
      if (parsed != null) {
        return parsed;
      }
    }
  }
  return 0;
}

// The drops count off a raw payload value: a number is the count,
// a list counts its entries (a payload that lists the dropped
// findings instead of counting them), a numeric string parses.
// Anything else reads as zero; whether a count was recorded at
// all is tracked separately by the caller.
int _dropsValue(Object? value) {
  if (value is num) {
    return value.toInt();
  }
  if (value is List<dynamic>) {
    return value.length;
  }
  if (value is String) {
    return int.tryParse(value) ?? 0;
  }
  return 0;
}

class RunDiffItem {
  const RunDiffItem({
    required this.key,
    required this.severity,
    required this.category,
    required this.title,
    required this.file,
  });

  final String key;
  final String severity;
  final String category;
  final String title;
  final String file;

  factory RunDiffItem.fromJson(Map<String, dynamic> json) {
    return RunDiffItem(
      key: _stringValue(json, 'key'),
      severity: _stringValue(json, 'severity'),
      category: _stringValue(json, 'category'),
      title: _stringValue(json, 'title'),
      file: _stringValue(json, 'file'),
    );
  }
}

class RunDiff {
  const RunDiff({
    required this.previousRunId,
    required this.newCount,
    required this.fixedCount,
    required this.openCount,
    this.newItems = const <RunDiffItem>[],
    this.fixedItems = const <RunDiffItem>[],
    this.stillOpen = const <RunDiffItem>[],
  });

  final String previousRunId;
  final int newCount;
  final int fixedCount;
  final int openCount;
  final List<RunDiffItem> newItems;
  final List<RunDiffItem> fixedItems;
  final List<RunDiffItem> stillOpen;

  factory RunDiff.fromJson(Map<String, dynamic> json) {
    List<RunDiffItem> parseList(String a, String b) {
      final Object? raw = json[a] ?? json[b];
      if (raw is! List<dynamic>) return const <RunDiffItem>[];
      return raw
          .whereType<Map<String, dynamic>>()
          .map(RunDiffItem.fromJson)
          .toList(growable: false);
    }

    return RunDiff(
      previousRunId: _stringValue(
        json,
        'previous_run_id',
      ),
      newCount: _intFromKeys(json, const <String>['new_count', 'NewCount']),
      fixedCount:
          _intFromKeys(json, const <String>['fixed_count', 'FixedCount']),
      openCount: _intFromKeys(json, const <String>['open_count', 'OpenCount']),
      newItems: parseList('new', 'New'),
      fixedItems: parseList('fixed', 'Fixed'),
      stillOpen: parseList('still_open', 'StillOpen'),
    );
  }
}

class RunDetail {
  const RunDetail({
    required this.run,
    required this.findings,
    this.groups = const <FindingGroup>[],
    this.diff,
  });

  final RunRecord run;
  final List<RunFinding> findings;

  // The server's grouped view of the same findings. Empty on runs
  // recorded before grouping landed; the detail view falls back to
  // the raw findings list for those so nothing renders blank.
  final List<FindingGroup> groups;
  final RunDiff? diff;

  // The detail payload is the run fields plus a findings list. Accept both
  // a flat object and one that nests the run under a "run" key so a small
  // server-side shape change does not break the tab.
  factory RunDetail.fromJson(Map<String, dynamic> json) {
    final Object? rawRun = json['run'];
    final Map<String, dynamic> runJson =
        rawRun is Map<String, dynamic> ? rawRun : json;
    final Object? rawFindings = json['findings'];
    final List<RunFinding> findings = rawFindings is List<dynamic>
        ? rawFindings
            .whereType<Map<String, dynamic>>()
            .map(RunFinding.fromJson)
            .toList(growable: false)
        : const <RunFinding>[];
    final Object? rawGroups = json['groups'];
    final List<FindingGroup> groups = rawGroups is List<dynamic>
        ? rawGroups
            .whereType<Map<String, dynamic>>()
            .map(FindingGroup.fromJson)
            .toList(growable: false)
        : const <FindingGroup>[];
    final Object? rawDiff = json['diff'];
    final RunDiff? diff = rawDiff is Map<String, dynamic>
        ? RunDiff.fromJson(rawDiff)
        : null;
    return RunDetail(
      run: RunRecord.fromJson(runJson),
      findings: findings,
      groups: groups,
      diff: diff,
    );
  }
}

// Mirror of the server's normalizeWebSource (cmd/workbench
// runs_api.go): turns a typed address into the canonical one the
// run will fetch, so the form can show the fetched address while
// the person is still typing. The server applies the same rules
// on submit and stays authoritative; this only drives the
// preview and the client-side validation wording. Returns null
// when the input cannot be a web address at all.
String? normalizedWebAddress(String sourceType, String rawInput) {
  String raw = rawInput.trim();
  if (raw.isEmpty) {
    return null;
  }
  if (sourceType == 'repo' && !raw.contains('://')) {
    final List<String> parts = raw.split('/');
    if (parts.length == 2 &&
        parts[0].isNotEmpty &&
        parts[1].isNotEmpty &&
        !parts[0].contains('.')) {
      raw = 'github.com/$raw';
    }
  }
  if (!raw.contains('://')) {
    raw = 'https://$raw';
  }
  final Uri? uri = Uri.tryParse(raw);
  if (uri == null) {
    return null;
  }
  final String scheme = uri.scheme.toLowerCase();
  if (scheme != 'http' && scheme != 'https') {
    return null;
  }
  final String host = uri.host.toLowerCase();
  if (host.isEmpty || (!host.contains('.') && host != 'localhost')) {
    return null;
  }
  final int? port = uri.hasPort ? uri.port : null;
  final bool keepPort = port != null &&
      !((scheme == 'https' && port == 443) ||
          (scheme == 'http' && port == 80));
  final StringBuffer out = StringBuffer('$scheme://$host');
  if (keepPort) {
    out.write(':$port');
  }
  out.write(uri.path);
  if (uri.hasQuery) {
    out.write('?${uri.query}');
  }
  return out.toString();
}

int severityRank(String severity) {
  switch (severity.trim().toLowerCase()) {
    case 'critical':
      return 5;
    case 'high':
      return 4;
    case 'medium':
    case 'med':
      return 3;
    case 'low':
      return 2;
    case 'info':
    case 'informational':
      return 1;
    default:
      return 0;
  }
}

String formatDurationSec(int seconds) {
  if (seconds <= 0) {
    return '';
  }
  final int h = seconds ~/ 3600;
  final int m = (seconds % 3600) ~/ 60;
  final int s = seconds % 60;
  if (h > 0) {
    if (s == 0 && m == 0) {
      return '${h}h';
    }
    if (s == 0) {
      return '${h}h ${m}m';
    }
    return '${h}h ${m}m ${s}s';
  }
  if (m > 0) {
    if (s == 0) {
      return '${m}m';
    }
    return '${m}m ${s}s';
  }
  return '${s}s';
}

class RunLogEvent {
  const RunLogEvent({
    required this.time,
    required this.level,
    required this.kind,
    required this.module,
    required this.event,
    required this.message,
    this.fields = const <String, String>{},
  });

  final DateTime? time;
  final String level;
  final String kind;
  final String module;
  final String event;
  final String message;
  final Map<String, String> fields;

  factory RunLogEvent.fromJson(Map<String, dynamic> json) {
    final Object? rawFields = json['fields'];
    final Map<String, String> parsedFields = <String, String>{};
    if (rawFields is Map<String, dynamic>) {
      for (final MapEntry<String, dynamic> entry in rawFields.entries) {
        if (entry.value != null) {
          parsedFields[entry.key] = entry.value.toString();
        }
      }
    }
    return RunLogEvent(
      time: _dateValue(json, 'time'),
      level: _stringValue(json, 'level'),
      kind: _stringValue(json, 'kind'),
      module: _stringValue(json, 'module'),
      event: _stringValue(json, 'event'),
      message: _stringValue(json, 'message'),
      fields: parsedFields,
    );
  }
}

class RunLogsPayload {
  const RunLogsPayload({
    required this.runId,
    required this.source,
    required this.count,
    required this.events,
  });

  final String runId;
  final String source;
  final int count;
  final List<RunLogEvent> events;

  factory RunLogsPayload.fromJson(Map<String, dynamic> json) {
    final Object? rawEvents = json['events'];
    return RunLogsPayload(
      runId: _stringValue(json, 'run_id'),
      source: _stringValue(json, 'source'),
      count: _intValue(json, 'count'),
      events: rawEvents is List<dynamic>
          ? rawEvents
              .whereType<Map<String, dynamic>>()
              .map(RunLogEvent.fromJson)
              .toList(growable: false)
          : const <RunLogEvent>[],
    );
  }
}

String _decodeBasicHtmlEntities(String text) {
  return text
      .replaceAll('&amp;', '&')
      .replaceAll('&lt;', '<')
      .replaceAll('&gt;', '>')
      .replaceAll('&quot;', '"')
      .replaceAll('&#39;', "'");
}

// Removes raw HTML tags and stray angle brackets from customer-facing
// headlines and plain prose so <> markup never leaks into the main UI.
String cleanMainUiText(String text) {
  String out = _decodeBasicHtmlEntities(text).trim();
  if (out.isEmpty) {
    return '';
  }
  out = out.replaceAllMapped(
    RegExp(r'<([a-zA-Z][a-zA-Z0-9:-]{0,16})>'),
    (Match m) => '${m.group(1)} ',
  );
  out = out.replaceAll(RegExp(r'<[^>]*>'), ' ');
  out = out.replaceAll('<', ' ').replaceAll('>', ' ');
  return out.replaceAll(RegExp(r'\s+'), ' ').trim();
}

// Turns raw HTML/attribute location dumps (such as `meta name="description"
// content="..."` or `title tag <title>...</title>`) into concise,
// customer-friendly labels with zero angle brackets or attribute dumps.
String cleanLocationLabel(String rawLocation) {
  final String raw = _decodeBasicHtmlEntities(rawLocation).trim();
  if (raw.isEmpty) {
    return '';
  }
  final String lower = raw.toLowerCase();
  if (lower.contains('name="description"') ||
      lower.contains("name='description'")) {
    return 'Meta description';
  }
  final RegExpMatch? ogMatch = RegExp(
    r'''property\s*=\s*["']?(og:[a-zA-Z0-9:_-]+)["']?''',
    caseSensitive: false,
  ).firstMatch(raw);
  if (ogMatch != null) {
    final String prop = ogMatch.group(1)!.toLowerCase();
    if (prop == 'og:title') {
      return 'Open Graph title (og:title)';
    }
    if (prop == 'og:description') {
      return 'Open Graph description (og:description)';
    }
    return 'Open Graph metadata ($prop)';
  }
  final RegExpMatch? metaNameMatch = RegExp(
    r'''\bmeta\b[^>]*\bname\s*=\s*["']([^"']+)["']''',
    caseSensitive: false,
  ).firstMatch(raw);
  if (metaNameMatch != null) {
    return 'Meta tag (${metaNameMatch.group(1)})';
  }
  if (lower.contains('<title>') || lower.startsWith('title tag')) {
    return 'Page title';
  }
  String cleaned = raw.replaceAll(RegExp(r'<[^>]*>'), ' ');
  cleaned = cleaned.replaceAll(
    RegExp(
      r'''\b(?:content|href|src|class|id|style|alt|decoding|loading|property|name)\s*=\s*"[^"]*"''',
      caseSensitive: false,
    ),
    ' ',
  );
  cleaned = cleaned.replaceAll(
    RegExp(
      r"""\b(?:content|href|src|class|id|style|alt|decoding|loading|property|name)\s*=\s*'[^']*'""",
      caseSensitive: false,
    ),
    ' ',
  );
  cleaned = cleaned.replaceAll('<', ' ').replaceAll('>', ' ');
  cleaned = cleaned.replaceAll(RegExp(r'\s+'), ' ').trim();
  if (cleaned.isEmpty) {
    return 'Page markup';
  }
  if (cleaned.length > 90) {
    return '${cleaned.substring(0, 87).trimRight()}...';
  }
  return cleaned;
}

class EvidencePresentation {
  const EvidencePresentation({
    required this.plainText,
    required this.proofCode,
  });

  final String plainText;
  final String proofCode;

  bool get hasAny => plainText.isNotEmpty || proofCode.isNotEmpty;
}

bool looksLikeMarkupOrCode(String s) {
  final String t = s.trim();
  if (t.isEmpty) {
    return false;
  }
  if (RegExp(r'<[a-zA-Z/][^>]*>').hasMatch(t)) {
    return true;
  }
  if (t.contains('fetch(') ||
      t.contains('if (') ||
      t.contains('=>') ||
      t.contains('function ') ||
      t.contains('const ') ||
      t.contains('var ')) {
    return true;
  }
  if (RegExp(r'\{[^}]*\}').hasMatch(t)) {
    return true;
  }
  final String lower = t.toLowerCase();
  if (lower.startsWith('meta name=') ||
      lower.startsWith('meta property=') ||
      lower.contains('href="') ||
      lower.contains('src="') ||
      lower.contains('class="')) {
    return true;
  }
  return false;
}

bool _looksPureCodeSnippet(String s) {
  final String t = s.trim();
  return t.startsWith('fetch(') ||
      t.startsWith('if (') ||
      t.startsWith('.') ||
      t.contains('=>') ||
      t.contains('function ') ||
      RegExp(r'^\{.*\}$').hasMatch(t);
}

String? _extractMetaContent(String source) {
  final RegExpMatch? dq = RegExp(
    r'''\bcontent\s*=\s*"([^"]+)"''',
    caseSensitive: false,
  ).firstMatch(source);
  if (dq != null) {
    return dq.group(1)!.trim();
  }
  final RegExpMatch? sq = RegExp(
    r"""\bcontent\s*=\s*'([^']+)'""",
    caseSensitive: false,
  ).firstMatch(source);
  if (sq != null) {
    return sq.group(1)!.trim();
  }
  return null;
}

String _formatTagProof(String rawLoc) {
  final String trimmed = rawLoc.trim();
  if (trimmed.contains('<') && trimmed.contains('>')) {
    return trimmed;
  }
  if (trimmed.toLowerCase().startsWith('meta ')) {
    return '<$trimmed>';
  }
  return trimmed;
}

EvidencePresentation buildEvidencePresentation({
  required String evidence,
  required String rawEvidence,
  required String rawLocation,
}) {
  final String raw =
      rawEvidence.trim().isNotEmpty ? rawEvidence.trim() : evidence.trim();
  final String loc = rawLocation.trim();
  if (raw.isEmpty && loc.isEmpty) {
    return const EvidencePresentation(plainText: '', proofCode: '');
  }

  String proofCode = '';
  if (looksLikeMarkupOrCode(raw)) {
    proofCode = raw;
  } else if (looksLikeMarkupOrCode(loc) &&
      (raw.isEmpty ||
          (raw.length < 40 && loc.toLowerCase().contains(raw.toLowerCase())))) {
    proofCode = _formatTagProof(loc);
  }

  String plainText = '';
  final String? metaFromRaw = _extractMetaContent(raw);
  final String? metaFromLoc =
      proofCode.isNotEmpty ? _extractMetaContent(loc) : null;
  if (metaFromRaw != null && metaFromRaw.isNotEmpty) {
    plainText = cleanMainUiText(metaFromRaw);
  } else if (metaFromLoc != null &&
      metaFromLoc.isNotEmpty &&
      raw.length < metaFromLoc.length) {
    plainText = cleanMainUiText(metaFromLoc);
  } else if (looksLikeMarkupOrCode(raw)) {
    if (!_looksPureCodeSnippet(raw)) {
      final String stripped = cleanMainUiText(raw);
      if (stripped.isNotEmpty && stripped != raw) {
        plainText = stripped;
      }
    }
  } else {
    plainText = cleanMainUiText(raw);
  }

  return EvidencePresentation(plainText: plainText, proofCode: proofCode);
}

