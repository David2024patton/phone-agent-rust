// The rule engine's owner controls, behind the admin engine
// doors (GET, PATCH, DELETE /api/admin/engine/rules and
// GET /api/admin/engine/stats). This lives in its own
// library, apart from the dashboard screen that renders it,
// for the same reason judge_route.dart does: the screen
// file pulls in web-only code a VM test can never load, and
// the contract here (response keys, the status set, the row
// wording) deserves tests against the real code.
//
// The engine is the deterministic half of the workbench:
// its catches cost zero LLM tokens. Seed rules ship with
// the engine; learned rules were distilled from panel
// findings and auto-verified against the run that produced
// them, and each carries its proof (the run it verified on
// and the quote it matched) inside its own record.

// One engine rule, as the list door reports it.
class EngineRuleEntry {
  const EngineRuleEntry({
    required this.id,
    required this.title,
    required this.origin,
    required this.status,
    required this.deleted,
    required this.hitsTotal,
    required this.disputesTotal,
    required this.disputeRate,
    required this.verifiedRunId,
    required this.matchedQuote,
  });

  final String id;
  final String title;
  final String origin;
  final String status;

  // True when the rule is a deleted seed rule kept as a
  // tombstone so a restart cannot reseed it back to active.
  final bool deleted;
  final int hitsTotal;
  final int disputesTotal;

  // Disputes over hits, 0 when the rule has never hit.
  final double disputeRate;

  // The verification proof for a learned rule: the run the
  // candidate verified against and the quote it matched
  // there. Empty for seed rules.
  final String verifiedRunId;
  final String matchedQuote;

  bool get isLearned => origin == 'learned';
  bool get isActive => status == 'active';

  factory EngineRuleEntry.fromJson(Map<String, dynamic> json) {
    return EngineRuleEntry(
      id: _stringValue(json, 'id'),
      title: _stringValue(json, 'title'),
      origin: _stringValue(json, 'origin'),
      status: _stringValue(json, 'status'),
      deleted: _boolValue(json, 'deleted'),
      hitsTotal: _intValue(json, 'hits_total'),
      disputesTotal: _intValue(json, 'disputes_total'),
      disputeRate: _doubleValue(json, 'dispute_rate'),
      verifiedRunId: _stringValue(json, 'verified_run_id'),
      matchedQuote: _stringValue(json, 'matched_quote'),
    );
  }
}

// Parses the list door's response body shape: an object
// carrying the rules under "rules", in rule id order.
List<EngineRuleEntry> parseEngineRules(Map<String, dynamic> json) {
  final List<EngineRuleEntry> rules = <EngineRuleEntry>[];
  final Object? raw = json['rules'];
  if (raw is List) {
    for (final Object? entry in raw) {
      if (entry is Map<String, dynamic>) {
        rules.add(EngineRuleEntry.fromJson(entry));
      }
    }
  }
  return rules;
}

// The statuses the PATCH door accepts, in the order the
// rule rows offer them. The value is what the API stores;
// the label is what the owner reads.
const List<({String value, String label})> kEngineRuleStatuses =
    <({String value, String label})>[
      (value: 'active', label: 'Active'),
      (value: 'quarantined', label: 'Quarantined'),
      (value: 'disabled', label: 'Disabled'),
    ];

String engineRuleStatusLabel(String status) {
  for (final ({String value, String label}) entry in kEngineRuleStatuses) {
    if (entry.value == status) {
      return entry.label;
    }
  }
  return status;
}

// The one-line counter summary under a rule's title: hits,
// disputes, and the dispute rate as a percentage.
String engineRuleCounterLine(EngineRuleEntry rule) {
  final String hits = rule.hitsTotal == 1 ? '1 hit' : '${rule.hitsTotal} hits';
  final String disputes =
      rule.disputesTotal == 1
          ? '1 dispute'
          : '${rule.disputesTotal} disputes';
  final String rate =
      rule.hitsTotal > 0
          ? ', dispute rate ${(rule.disputeRate * 100).toStringAsFixed(1)}%'
          : '';
  return '$hits, $disputes$rate';
}

// The verification proof line for a learned rule, or the
// plain origin line for a seed rule.
String engineRuleProofLine(EngineRuleEntry rule) {
  if (!rule.isLearned) {
    return 'Seed rule, ships with the engine.';
  }
  if (rule.verifiedRunId.isEmpty) {
    return 'Learned rule, verification proof not recorded.';
  }
  if (rule.matchedQuote.isEmpty) {
    return 'Learned rule, verified on run ${rule.verifiedRunId}.';
  }
  return 'Learned rule, verified on run ${rule.verifiedRunId}, matched: "${rule.matchedQuote}"';
}

// One run's ROI row, as the ROI door reports it: what the
// engine caught on that run, what the panel spent, and the
// two measured times (the precheck's own milliseconds and
// the panel's seconds).
class EngineROIRun {
  const EngineROIRun({
    required this.runId,
    required this.owner,
    required this.title,
    required this.status,
    required this.engineFindings,
    required this.panelInputTokens,
    required this.panelOutputTokens,
    required this.estimatedTokensSaved,
    required this.precheckMs,
    required this.precheckRecorded,
    required this.panelSeconds,
    required this.completedAt,
  });

  final String runId;
  final String owner;
  final String title;
  final String status;
  final int engineFindings;
  final int panelInputTokens;
  final int panelOutputTokens;

  // An estimate (findings times the server's configured
  // per-finding constant), never a measurement; the report
  // carries the constant and its basis beside it.
  final int estimatedTokensSaved;
  final int precheckMs;

  // False when the run carries no precheck stamp (the
  // engine was off, or the run predates the stamp): the
  // precheck time is then unknown, not zero.
  final bool precheckRecorded;
  final int panelSeconds;
  final String completedAt;

  factory EngineROIRun.fromJson(Map<String, dynamic> json) {
    return EngineROIRun(
      runId: _stringValue(json, 'run_id'),
      owner: _stringValue(json, 'owner'),
      title: _stringValue(json, 'title'),
      status: _stringValue(json, 'status'),
      engineFindings: _intValue(json, 'engine_findings'),
      panelInputTokens: _intValue(json, 'panel_input_tokens'),
      panelOutputTokens: _intValue(json, 'panel_output_tokens'),
      estimatedTokensSaved: _intValue(json, 'estimated_tokens_saved'),
      precheckMs: _intValue(json, 'precheck_ms'),
      precheckRecorded: _boolValue(json, 'precheck_recorded'),
      panelSeconds: _intValue(json, 'panel_seconds'),
      completedAt: _stringValue(json, 'completed_at'),
    );
  }
}

// The ROI door's whole-history totals. The rows in a
// report are a capped view; the totals always cover every
// run the store holds.
class EngineROITotals {
  const EngineROITotals({
    required this.runs,
    required this.runsWithEngineFindings,
    required this.engineFindings,
    required this.panelInputTokens,
    required this.panelOutputTokens,
    required this.estimatedTokensSaved,
    required this.precheckMs,
    required this.precheckRecordedRuns,
    required this.panelSeconds,
  });

  final int runs;
  final int runsWithEngineFindings;
  final int engineFindings;
  final int panelInputTokens;
  final int panelOutputTokens;
  final int estimatedTokensSaved;
  final int precheckMs;

  // How many runs the precheck total covers: runs without
  // a stamp are excluded, and the wording says so.
  final int precheckRecordedRuns;
  final int panelSeconds;

  factory EngineROITotals.fromJson(Map<String, dynamic> json) {
    return EngineROITotals(
      runs: _intValue(json, 'runs'),
      runsWithEngineFindings: _intValue(json, 'runs_with_engine_findings'),
      engineFindings: _intValue(json, 'engine_findings'),
      panelInputTokens: _intValue(json, 'panel_input_tokens'),
      panelOutputTokens: _intValue(json, 'panel_output_tokens'),
      estimatedTokensSaved: _intValue(json, 'estimated_tokens_saved'),
      precheckMs: _intValue(json, 'precheck_ms'),
      precheckRecordedRuns: _intValue(json, 'precheck_recorded_runs'),
      panelSeconds: _intValue(json, 'panel_seconds'),
    );
  }
}

// The ROI door's response: capped per-run rows, totals,
// and the estimate's constant and basis.
class EngineROIReport {
  const EngineROIReport({
    required this.runs,
    required this.totals,
    required this.tokensSavedPerFinding,
    required this.estimateBasis,
  });

  final List<EngineROIRun> runs;
  final EngineROITotals totals;
  final int tokensSavedPerFinding;
  final String estimateBasis;

  factory EngineROIReport.fromJson(Map<String, dynamic> json) {
    final List<EngineROIRun> runs = <EngineROIRun>[];
    final Object? raw = json['runs'];
    if (raw is List) {
      for (final Object? entry in raw) {
        if (entry is Map<String, dynamic>) {
          runs.add(EngineROIRun.fromJson(entry));
        }
      }
    }
    final Object? totalsRaw = json['totals'];
    return EngineROIReport(
      runs: runs,
      totals:
          totalsRaw is Map<String, dynamic>
              ? EngineROITotals.fromJson(totalsRaw)
              : const EngineROITotals(
                runs: 0,
                runsWithEngineFindings: 0,
                engineFindings: 0,
                panelInputTokens: 0,
                panelOutputTokens: 0,
                estimatedTokensSaved: 0,
                precheckMs: 0,
                precheckRecordedRuns: 0,
                panelSeconds: 0,
              ),
      tokensSavedPerFinding: _intValue(json, 'tokens_saved_per_finding'),
      estimateBasis: _stringValue(json, 'estimate_basis'),
    );
  }
}

// The totals headline for the ROI block: what the engine
// caught, the estimated saving (labeled an estimate, with
// the constant named), and the measured time contrast.
String engineROITotalsLine(EngineROIReport report) {
  final EngineROITotals t = report.totals;
  final String catches =
      t.engineFindings == 1
          ? '1 zero-token catch'
          : '${t.engineFindings} zero-token catches';
  final String runs =
      t.runsWithEngineFindings == 1
          ? '1 run'
          : '${t.runsWithEngineFindings} runs';
  final String precheck =
      t.precheckRecordedRuns > 0
          ? 'Prechecks took ${(t.precheckMs / 1000).toStringAsFixed(1)}s total across ${t.precheckRecordedRuns} stamped runs; panels took ${t.panelSeconds}s.'
          : 'No run carries a precheck time stamp yet; panels took ${t.panelSeconds}s.';
  return '$catches across $runs. Estimated tokens saved: ${t.estimatedTokensSaved} (estimate at ${report.tokensSavedPerFinding} per catch). $precheck';
}

// One run's ROI line under the totals: the catch count,
// the estimated saving, and the measured times.
String engineROIRunLine(EngineROIRun run) {
  final String catches =
      run.engineFindings == 1
          ? '1 engine catch'
          : '${run.engineFindings} engine catches';
  final String precheck =
      run.precheckRecorded
          ? 'precheck ${(run.precheckMs / 1000).toStringAsFixed(1)}s'
          : 'precheck not stamped';
  return '$catches, est. ${run.estimatedTokensSaved} tokens saved, $precheck, panel ${run.panelSeconds}s, panel tokens ${run.panelInputTokens + run.panelOutputTokens}';
}

String _stringValue(Map<String, dynamic> json, String key) {
  final Object? value = json[key];
  return value is String ? value : '';
}

bool _boolValue(Map<String, dynamic> json, String key) {
  final Object? value = json[key];
  return value is bool ? value : false;
}

int _intValue(Map<String, dynamic> json, String key) {
  final Object? value = json[key];
  if (value is int) {
    return value;
  }
  if (value is num) {
    return value.toInt();
  }
  return 0;
}

double _doubleValue(Map<String, dynamic> json, String key) {
  final Object? value = json[key];
  if (value is num) {
    return value.toDouble();
  }
  return 0;
}
