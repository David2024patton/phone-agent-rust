// The pack stage contract: what the pack-fed pipeline's admin
// doors report, as plain models plus the wording the Pack Stage
// screen renders. The doors are the judge shelf (Lane A,
// GET /api/admin/judge-fits), the pack bundles (Lane B,
// GET /api/admin/pack-bundles/{id}), the calibration list
// (Lane C, GET /api/admin/pack-calibrations), the pack pipeline
// switch (Lane D, GET /api/admin/pack-pipeline), and the
// sandbox stage switch (Lane F, GET /api/admin/sandbox-stage).
//
// This lives in its own library, apart from the screen that
// renders it, for the same reason engine_rules.dart does: the
// screen pulls in web-shaped code a VM test can never load,
// and the contract here (response keys, nullable fit numbers,
// the verdict set, the row wording) deserves tests against the
// real code.
//
// Numbers are carried and printed exactly as the doors report
// them. Nothing here recomputes, rescales, or rounds a door
// value into a different meaning: a context window prints as
// the integer the shelf stored, and a calibration factor
// prints as the number verify_pack printed.

// The roles the server's admin gate accepts, mirrored from
// the dashboard's rule (owner or admin). The pack stage doors
// are admin-only, so the tile and the screen both gate on
// this: a member is told plainly instead of being shown door
// refusals.
bool packStageIsPrivileged(String role) {
  final String normalized = role.trim().toLowerCase();
  return normalized == 'owner' || normalized == 'admin';
}

// One fitted judge, as the shelf list door reports it. The
// four context numbers are nullable on the wire: a fit whose
// script could not read a number stores null there, and the
// screen says "not reported" rather than inventing a value.
class JudgeFitEntry {
  const JudgeFitEntry({
    required this.id,
    required this.kind,
    required this.baseUrl,
    required this.model,
    required this.judge,
    required this.server,
    required this.contextSource,
    required this.modelMaxContext,
    required this.servedContext,
    required this.effectiveContext,
    required this.sliceBudget,
    required this.bindingLimit,
    required this.verdict,
    required this.instructionsTokens,
    required this.outputReserveTokens,
    required this.gpuPoolVramBytes,
    required this.gpuPoolFreeVramBytes,
    required this.fittedAt,
    required this.hasPrevious,
    required this.previousFittedAt,
    required this.driftState,
    required this.driftLines,
    required this.driftCheckedAt,
    required this.updatedBy,
  });

  // The shelf identity (kind, address, and model folded by
  // the server); the calibration list joins on this value.
  final String id;
  final String kind;
  final String baseUrl;
  final String model;

  // The judge and server names the fit script itself printed.
  final String judge;
  final String server;

  // The counting provenance label the fit script stamped:
  // MEASURED, LOOKED_UP, or ESTIMATED.
  final String contextSource;

  // Trained max context, as the script reported it.
  final int? modelMaxContext;

  // Context the server actually serves.
  final int? servedContext;

  // The window a pack may plan against, after every limit.
  final int? effectiveContext;

  // The per-slice token budget the fit derived.
  final int? sliceBudget;

  // The name of the limit that bound the effective window.
  final String bindingLimit;

  // The fit script's own verdict line, when it printed one.
  final String verdict;
  final int instructionsTokens;
  final int outputReserveTokens;
  final int? gpuPoolVramBytes;
  final int? gpuPoolFreeVramBytes;
  final String fittedAt;
  final bool hasPrevious;
  final String previousFittedAt;

  // unchecked, clean, or drift.
  final String driftState;
  final List<String> driftLines;
  final String driftCheckedAt;
  final String updatedBy;

  factory JudgeFitEntry.fromJson(Map<String, dynamic> json) {
    return JudgeFitEntry(
      id: _stringValue(json, 'id'),
      kind: _stringValue(json, 'kind'),
      baseUrl: _stringValue(json, 'base_url'),
      model: _stringValue(json, 'model'),
      judge: _stringValue(json, 'judge'),
      server: _stringValue(json, 'server'),
      contextSource: _stringValue(json, 'context_source'),
      modelMaxContext: _intValueOrNull(json, 'model_max_context'),
      servedContext: _intValueOrNull(json, 'served_context'),
      effectiveContext: _intValueOrNull(json, 'effective_context'),
      sliceBudget: _intValueOrNull(json, 'slice_budget'),
      bindingLimit: _stringValue(json, 'binding_limit'),
      verdict: _stringValue(json, 'verdict'),
      instructionsTokens: _intValue(json, 'instructions_tokens'),
      outputReserveTokens: _intValue(json, 'output_reserve_tokens'),
      gpuPoolVramBytes: _intValueOrNull(json, 'gpu_pool_vram_bytes'),
      gpuPoolFreeVramBytes: _intValueOrNull(json, 'gpu_pool_free_vram_bytes'),
      fittedAt: _stringValue(json, 'fitted_at'),
      hasPrevious: _boolValue(json, 'has_previous'),
      previousFittedAt: _stringValue(json, 'previous_fitted_at'),
      driftState: _stringValue(json, 'drift_state'),
      driftLines: _stringListValue(json, 'drift_lines'),
      driftCheckedAt: _stringValue(json, 'drift_checked_at'),
      updatedBy: _stringValue(json, 'updated_by'),
    );
  }
}

// The shelf list door's answer: the readiness flag plus the
// fitted judges. Configured means the pack tools are ready
// (the audit pack scripts are present on the server and the
// shelf storage is attached), so a fit could actually run
// and be kept.
class PackShelf {
  const PackShelf({required this.configured, required this.judges});

  final bool configured;
  final List<JudgeFitEntry> judges;

  factory PackShelf.fromJson(Map<String, dynamic> json) {
    final List<JudgeFitEntry> judges = <JudgeFitEntry>[];
    final Object? raw = json['judges'];
    if (raw is List) {
      for (final Object? entry in raw) {
        if (entry is Map<String, dynamic>) {
          judges.add(JudgeFitEntry.fromJson(entry));
        }
      }
    }
    return PackShelf(
      configured: _boolValue(json, 'configured'),
      judges: judges,
    );
  }
}

// The verdict a calibration replaced, headline fields only.
class PackCalibrationPrevious {
  const PackCalibrationPrevious({
    required this.verdict,
    required this.factor,
    required this.skipReason,
    required this.bundleId,
    required this.calibratedAt,
  });

  final String verdict;
  final num factor;
  final String skipReason;
  final String bundleId;
  final String calibratedAt;

  factory PackCalibrationPrevious.fromJson(Map<String, dynamic> json) {
    return PackCalibrationPrevious(
      verdict: _stringValue(json, 'verdict'),
      factor: _numValue(json, 'factor'),
      skipReason: _stringValue(json, 'skip_reason'),
      bundleId: _stringValue(json, 'bundle_id'),
      calibratedAt: _stringValue(json, 'calibrated_at'),
    );
  }
}

// One calibration verdict, as the calibration list door
// reports it. The record key is the judge identity, so a
// shelf entry and its calibration share the id.
class PackCalibrationEntry {
  const PackCalibrationEntry({
    required this.id,
    required this.judge,
    required this.kind,
    required this.baseUrl,
    required this.model,
    required this.verdict,
    required this.factor,
    required this.skipReason,
    required this.localTokens,
    required this.serverTokens,
    required this.differencePercent,
    required this.bundleId,
    required this.packFile,
    required this.sourceStamp,
    required this.countingBefore,
    required this.calibratedAt,
    required this.previous,
    required this.updatedBy,
  });

  final String id;
  final String judge;
  final String kind;
  final String baseUrl;
  final String model;

  // CALIBRATED, MISCALIBRATED, or SKIPPED.
  final String verdict;

  // The correction factor the script printed (1 when the
  // verdict is CALIBRATED). Carried as the number the door
  // sent, never rescaled.
  final num factor;

  // Why the calibration was skipped, verbatim, when it was.
  final String skipReason;
  final int localTokens;
  final int serverTokens;
  final num differencePercent;
  final String bundleId;
  final String packFile;
  final String sourceStamp;

  // The counting label the judge carried before this
  // calibration (the shelf's provenance label at the time).
  final String countingBefore;
  final String calibratedAt;
  final PackCalibrationPrevious? previous;
  final String updatedBy;

  factory PackCalibrationEntry.fromJson(Map<String, dynamic> json) {
    final Object? previousRaw = json['previous'];
    return PackCalibrationEntry(
      id: _stringValue(json, 'id'),
      judge: _stringValue(json, 'judge'),
      kind: _stringValue(json, 'kind'),
      baseUrl: _stringValue(json, 'base_url'),
      model: _stringValue(json, 'model'),
      verdict: _stringValue(json, 'verdict'),
      factor: _numValue(json, 'factor'),
      skipReason: _stringValue(json, 'skip_reason'),
      localTokens: _intValue(json, 'local_tokens'),
      serverTokens: _intValue(json, 'server_tokens'),
      differencePercent: _numValue(json, 'difference_percent'),
      bundleId: _stringValue(json, 'bundle_id'),
      packFile: _stringValue(json, 'pack_file'),
      sourceStamp: _stringValue(json, 'source_stamp'),
      countingBefore: _stringValue(json, 'counting_before'),
      calibratedAt: _stringValue(json, 'calibrated_at'),
      previous: previousRaw is Map<String, dynamic>
          ? PackCalibrationPrevious.fromJson(previousRaw)
          : null,
      updatedBy: _stringValue(json, 'updated_by'),
    );
  }
}

// The calibration list door's answer: the readiness flag
// plus every recorded verdict.
class PackCalibrationList {
  const PackCalibrationList({
    required this.configured,
    required this.calibrations,
  });

  final bool configured;
  final List<PackCalibrationEntry> calibrations;

  factory PackCalibrationList.fromJson(Map<String, dynamic> json) {
    final List<PackCalibrationEntry> calibrations = <PackCalibrationEntry>[];
    final Object? raw = json['calibrations'];
    if (raw is List) {
      for (final Object? entry in raw) {
        if (entry is Map<String, dynamic>) {
          calibrations.add(PackCalibrationEntry.fromJson(entry));
        }
      }
    }
    return PackCalibrationList(
      configured: _boolValue(json, 'configured'),
      calibrations: calibrations,
    );
  }
}

// The pack pipeline switch's posture, as its door reports
// it: the posture in force, which layer holds it off when
// it is off, and each layer's own state.
class PackPipelineState {
  const PackPipelineState({
    required this.enabled,
    required this.offLayer,
    required this.configEnabled,
    required this.storedSaved,
    required this.storageConfigured,
  });

  final bool enabled;

  // "", "config", or "stored": the layer holding the
  // pipeline off, empty when it is on.
  final String offLayer;
  final bool configEnabled;
  final bool storedSaved;
  final bool storageConfigured;

  factory PackPipelineState.fromJson(Map<String, dynamic> json) {
    return PackPipelineState(
      enabled: _boolValue(json, 'enabled'),
      offLayer: _stringValue(json, 'off_layer'),
      configEnabled: _boolValue(json, 'config_enabled'),
      storedSaved: _boolValue(json, 'stored_saved'),
      storageConfigured: _boolValue(json, 'storage_configured'),
    );
  }
}

// The sandbox stage switch's posture, as its door reports
// it: the posture in force, the stage's own reason line
// when it is off, and the engine the stage would run.
class SandboxStageState {
  const SandboxStageState({
    required this.enabled,
    required this.postureReason,
    required this.configEnabled,
    required this.storedSaved,
    required this.storageConfigured,
    required this.engine,
    required this.engineVersion,
    required this.toolchainImage,
  });

  final bool enabled;

  // The stage's own words for its posture (for example the
  // named opt-out), empty when it is on.
  final String postureReason;
  final bool configEnabled;
  final bool storedSaved;
  final bool storageConfigured;
  final String engine;
  final String engineVersion;
  final String toolchainImage;

  factory SandboxStageState.fromJson(Map<String, dynamic> json) {
    return SandboxStageState(
      enabled: _boolValue(json, 'enabled'),
      postureReason: _stringValue(json, 'posture_reason'),
      configEnabled: _boolValue(json, 'config_enabled'),
      storedSaved: _boolValue(json, 'stored_saved'),
      storageConfigured: _boolValue(json, 'storage_configured'),
      engine: _stringValue(json, 'engine'),
      engineVersion: _stringValue(json, 'engine_version'),
      toolchainImage: _stringValue(json, 'toolchain_image'),
    );
  }
}

// One slice of a bundle, as the verify gate counted it.
class PackSliceFact {
  const PackSliceFact({
    required this.index,
    required this.file,
    required this.tokens,
    required this.files,
    required this.header,
  });

  final int index;
  final String file;
  final int tokens;
  final int files;

  // Which header the slice carries (the full instructions
  // or the slim header), in the builder's own words.
  final String header;

  factory PackSliceFact.fromJson(Map<String, dynamic> json) {
    return PackSliceFact(
      index: _intValue(json, 'index'),
      file: _stringValue(json, 'file'),
      tokens: _intValue(json, 'tokens'),
      files: _intValue(json, 'files'),
      header: _stringValue(json, 'header'),
    );
  }
}

// One file the slicer could not place in any slice at the
// budget. A bundle fact, not a failure.
class PackOversizeFact {
  const PackOversizeFact({required this.path, required this.tokens});

  final String path;
  final int tokens;

  factory PackOversizeFact.fromJson(Map<String, dynamic> json) {
    return PackOversizeFact(
      path: _stringValue(json, 'path'),
      tokens: _intValue(json, 'tokens'),
    );
  }
}

// A bundle's manifest, as the bundle door reports it: the
// stored record of one pack build.
class PackBundleManifest {
  const PackBundleManifest({
    required this.formatVersion,
    required this.id,
    required this.runId,
    required this.mode,
    required this.kernelName,
    required this.baseRef,
    required this.sourceCommit,
    required this.sourceStamp,
    required this.branch,
    required this.dirtyFiles,
    required this.sliceBudget,
    required this.modeBudget,
    required this.packFiles,
    required this.sliceCount,
    required this.slices,
    required this.oversize,
    required this.scrubFired,
    required this.scrubReplacements,
    required this.verifySliceVerdict,
    required this.verifyModePackVerdict,
    required this.verifyCounting,
    required this.createdAt,
  });

  final int formatVersion;
  final String id;

  // The run the bundle was built for; empty for a bundle
  // built ahead of any run.
  final String runId;
  final String mode;
  final String kernelName;
  final String baseRef;
  final String sourceCommit;
  final String sourceStamp;
  final String branch;
  final int dirtyFiles;
  final int sliceBudget;
  final int modeBudget;
  final List<String> packFiles;
  final int sliceCount;
  final List<PackSliceFact> slices;
  final List<PackOversizeFact> oversize;

  // The secret scrub's record: whether it fired and how
  // many replacements it made.
  final bool scrubFired;
  final int scrubReplacements;

  // The verify gate's verdicts and the counting label the
  // counts carry.
  final String verifySliceVerdict;
  final String verifyModePackVerdict;
  final String verifyCounting;
  final String createdAt;

  factory PackBundleManifest.fromJson(Map<String, dynamic> json) {
    final List<PackSliceFact> slices = <PackSliceFact>[];
    final Object? slicesRaw = json['slices'];
    if (slicesRaw is List) {
      for (final Object? entry in slicesRaw) {
        if (entry is Map<String, dynamic>) {
          slices.add(PackSliceFact.fromJson(entry));
        }
      }
    }
    final List<PackOversizeFact> oversize = <PackOversizeFact>[];
    final Object? oversizeRaw = json['oversize'];
    if (oversizeRaw is List) {
      for (final Object? entry in oversizeRaw) {
        if (entry is Map<String, dynamic>) {
          oversize.add(PackOversizeFact.fromJson(entry));
        }
      }
    }
    final Object? scrubRaw = json['scrub'];
    final Map<String, dynamic> scrub =
        scrubRaw is Map<String, dynamic> ? scrubRaw : const <String, dynamic>{};
    final Object? verifyRaw = json['verify'];
    final Map<String, dynamic> verify = verifyRaw is Map<String, dynamic>
        ? verifyRaw
        : const <String, dynamic>{};
    return PackBundleManifest(
      formatVersion: _intValue(json, 'format_version'),
      id: _stringValue(json, 'id'),
      runId: _stringValue(json, 'run_id'),
      mode: _stringValue(json, 'mode'),
      kernelName: _stringValue(json, 'kernel_name'),
      baseRef: _stringValue(json, 'base_ref'),
      sourceCommit: _stringValue(json, 'source_commit'),
      sourceStamp: _stringValue(json, 'source_stamp'),
      branch: _stringValue(json, 'branch'),
      dirtyFiles: _intValue(json, 'dirty_files'),
      sliceBudget: _intValue(json, 'slice_budget'),
      modeBudget: _intValue(json, 'mode_budget'),
      packFiles: _stringListValue(json, 'pack_files'),
      sliceCount: _intValue(json, 'slice_count'),
      slices: slices,
      oversize: oversize,
      scrubFired: _boolValue(scrub, 'fired'),
      scrubReplacements: _intValue(scrub, 'replacements'),
      verifySliceVerdict: _stringValue(verify, 'slice_verdict'),
      verifyModePackVerdict: _stringValue(verify, 'mode_pack_verdict'),
      verifyCounting: _stringValue(verify, 'counting'),
      createdAt: _stringValue(json, 'created_at'),
    );
  }
}

// The calibration recorded for one shelved judge, joined on
// the judge identity the two doors share. Null when the
// judge has never been calibrated.
PackCalibrationEntry? calibrationForJudge(
  List<PackCalibrationEntry> calibrations,
  String judgeId,
) {
  for (final PackCalibrationEntry entry in calibrations) {
    if (entry.id == judgeId) {
      return entry;
    }
  }
  return null;
}

// The calibration list in the order the activity card
// shows it: newest verdict first, by the door's own
// calibrated_at stamp. Entries whose stamp does not parse
// keep their door order at the end.
List<PackCalibrationEntry> calibrationsNewestFirst(
  List<PackCalibrationEntry> calibrations,
) {
  final List<PackCalibrationEntry> sorted =
      List<PackCalibrationEntry>.of(calibrations);
  sorted.sort((PackCalibrationEntry a, PackCalibrationEntry b) {
    final DateTime? at = DateTime.tryParse(a.calibratedAt);
    final DateTime? bt = DateTime.tryParse(b.calibratedAt);
    if (at != null && bt != null) {
      return bt.compareTo(at);
    }
    if (at != null) {
      return -1;
    }
    if (bt != null) {
      return 1;
    }
    return 0;
  });
  return sorted;
}

// A door number as the screen prints it: the integer
// itself, or the plain words for a number the door did
// not report.
String packNumberText(int? value) {
  return value == null ? 'not reported' : '$value';
}

// A door number that may have arrived as an int or a
// double (a factor, a percentage), printed as the door
// sent it.
String packNumText(num value) {
  return value.toString();
}

// The shelf row's headline: the judge name the fit script
// printed, falling back to the model, then the identity.
String packFitTitle(JudgeFitEntry fit) {
  if (fit.judge.isNotEmpty) {
    return fit.judge;
  }
  if (fit.model.isNotEmpty) {
    return fit.model;
  }
  return fit.id;
}

// The fit numbers line under a judge's name: the four
// context numbers the fit stored, each labeled, each
// exactly as reported.
String packFitNumbersLine(JudgeFitEntry fit) {
  return 'Trained max: ${packNumberText(fit.modelMaxContext)}. '
      'Served: ${packNumberText(fit.servedContext)}. '
      'Effective window: ${packNumberText(fit.effectiveContext)}. '
      'Slice budget: ${packNumberText(fit.sliceBudget)}.';
}

// The counting line under the numbers: the provenance
// label the fit script stamped, and the limit that bound
// the window, in the script's own words.
String packFitCountingLine(JudgeFitEntry fit) {
  final StringBuffer buffer = StringBuffer(
    'Counting: ${fit.contextSource.isEmpty ? 'not reported' : fit.contextSource}.',
  );
  if (fit.bindingLimit.isNotEmpty) {
    buffer.write(' Binding limit: ${fit.bindingLimit}.');
  }
  if (fit.verdict.isNotEmpty) {
    buffer.write(' Fit verdict: ${fit.verdict}.');
  }
  return buffer.toString();
}

// The drift line for a shelf row, from the door's drift
// state and its checked stamp.
String packFitDriftLine(JudgeFitEntry fit) {
  switch (fit.driftState) {
    case 'clean':
      return fit.driftCheckedAt.isEmpty
          ? 'Drift: clean.'
          : 'Drift: clean, checked ${fit.driftCheckedAt}.';
    case 'drift':
      return fit.driftCheckedAt.isEmpty
          ? 'Drift: drift detected.'
          : 'Drift: drift detected, checked ${fit.driftCheckedAt}.';
    default:
      return 'Drift: not checked yet.';
  }
}

// The one-word reading of a calibration verdict.
String packCalibrationVerdictWord(String verdict) {
  switch (verdict) {
    case 'CALIBRATED':
      return 'Calibrated';
    case 'MISCALIBRATED':
      return 'Miscalibrated';
    case 'SKIPPED':
      return 'Skipped';
    default:
      return verdict;
  }
}

// The calibration line for a shelf row or an activity row:
// the verdict, the counts it compared, and the factor or
// the skip reason, all as the door reported them.
String packCalibrationSummary(PackCalibrationEntry entry) {
  switch (entry.verdict) {
    case 'CALIBRATED':
      return 'Calibrated: local count ${entry.localTokens}, server count '
          '${entry.serverTokens}, difference ${packNumText(entry.differencePercent)}%. '
          'Counting for this judge is measured.';
    case 'MISCALIBRATED':
      return 'Miscalibrated: local count ${entry.localTokens}, server count '
          '${entry.serverTokens}, difference ${packNumText(entry.differencePercent)}%. '
          'Correction factor ${packNumText(entry.factor)} is applied before dispatch.';
    case 'SKIPPED':
      return entry.skipReason.isEmpty
          ? 'Skipped.'
          : 'Skipped: ${entry.skipReason}';
    default:
      return entry.verdict;
  }
}

// The pipeline switch line for the state card.
String packPipelineStateLine(PackPipelineState state) {
  if (state.enabled) {
    return 'Pack pipeline: on. Repo runs are judged from verified packs.';
  }
  final String layer = switch (state.offLayer) {
    'config' => 'the server config layer',
    'stored' => 'the saved setting layer',
    _ => 'an unnamed layer',
  };
  return 'Pack pipeline: off (named opt-out, held at $layer). '
      'Repo runs take the legacy path while it is off.';
}

// The sandbox stage switch line for the state card: the
// posture, then the engine facts the door reported.
String packSandboxStateLine(SandboxStageState state) {
  final StringBuffer buffer = StringBuffer();
  if (state.enabled) {
    buffer.write('Sandbox stage: on. Candidate fixes are gated in a sandbox.');
  } else {
    buffer.write('Sandbox stage: off (named opt-out).');
    if (state.postureReason.isNotEmpty) {
      buffer.write(' ${state.postureReason}');
    }
  }
  if (state.engine.isNotEmpty) {
    buffer.write(' Engine: ${state.engine}');
    if (state.engineVersion.isNotEmpty) {
      buffer.write(' ${state.engineVersion}');
    }
    buffer.write('.');
  }
  if (state.toolchainImage.isNotEmpty) {
    buffer.write(' Toolchain image: ${state.toolchainImage}.');
  }
  return buffer.toString();
}

// The bundle popup's summary line: the build mode, the
// slice shape, and the verify gate's verdicts, all as the
// manifest reports them.
String packBundleSummaryLine(PackBundleManifest bundle) {
  final String slices =
      bundle.sliceCount == 1 ? '1 slice' : '${bundle.sliceCount} slices';
  return 'Mode ${bundle.mode}, $slices, slice budget ${bundle.sliceBudget} tokens. '
      'Verify: slices ${bundle.verifySliceVerdict}, mode pack '
      '${bundle.verifyModePackVerdict}, counting ${bundle.verifyCounting}.';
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

int? _intValueOrNull(Map<String, dynamic> json, String key) {
  final Object? value = json[key];
  if (value is int) {
    return value;
  }
  if (value is num) {
    return value.toInt();
  }
  return null;
}

num _numValue(Map<String, dynamic> json, String key) {
  final Object? value = json[key];
  if (value is num) {
    return value;
  }
  return 0;
}

List<String> _stringListValue(Map<String, dynamic> json, String key) {
  final Object? value = json[key];
  if (value is List) {
    return value.whereType<String>().toList(growable: false);
  }
  return const <String>[];
}
