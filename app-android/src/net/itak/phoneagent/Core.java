package net.itak.phoneagent;

import android.content.Context;
import android.content.pm.PackageInfo;
import android.os.Build;

import java.util.TimeZone;

/**
 * Java face over the Rust core (libphoneagent.so). All app logic
 * lives in Rust: settings, telemetry pulses, the model catalog and
 * fit verdicts, selection, downloads, and update checks. This class
 * only gathers the Android-side facts the core needs at setup and
 * declares the native calls.
 */
public final class Core {
    static {
        System.loadLibrary("ggml-base");
        System.loadLibrary("ggml-cpu");
        System.loadLibrary("ggml");
        System.loadLibrary("llama");
        System.loadLibrary("phoneagent");
    }

    /** Download progress, reported by the Rust core as it works. */
    public interface ProgressCallback {
        void onProgress(long done, long total);
    }

    private Core() {}

    /**
     * Hand the core the facts only Android can provide: the app
     * files directory, the app version name, the device model, the
     * Android release, and the local UTC offset in seconds.
     * Idempotent on the Rust side, so both the activity and the
     * download service call it on start.
     */
    public static void setup(Context ctx) {
        String filesDir = ctx.getFilesDir().getAbsolutePath();
        String appVersion = "";
        try {
            PackageInfo info = ctx.getPackageManager()
                .getPackageInfo(ctx.getPackageName(), 0);
            if (info.versionName != null) appVersion = info.versionName;
        } catch (Exception ignored) {}
        int utcOffsetSecs = (int) (TimeZone.getDefault()
            .getOffset(System.currentTimeMillis()) / 1000);
        nativeSetup(filesDir, appVersion, Build.MODEL,
            Build.VERSION.RELEASE, utcOffsetSecs);
    }

    public static native void nativeSetup(String filesDir, String appVersion,
        String device, String androidRelease, int utcOffsetSecs);
    public static native void nativeDiag(String msg);
    public static native void nativePulse(String event);
    public static native boolean nativePulseIsOn();
    public static native void nativePulseSetOn(boolean on);
    /** The reopen last conversation switch (0.36.114): the
     *  named core setting reopen_last_conversation_enabled,
     *  on by default. Read by the Settings switch row and
     *  written by its toggle, through the core's settings
     *  save road. */
    public static native boolean nativeReopenLastConversationEnabled();
    public static native boolean nativeSetReopenLastConversationEnabled(
        boolean on);
    /** The reopen decision (0.36.114) as one JSON object:
     *  {"route":"thread","threadId":...} or
     *  {"route":"home","reason":...}. The shell supplies
     *  the remembered thread id and whether that thread
     *  still exists; the core decides. Asked at cold start
     *  with the global remembered id and on a room entry
     *  (0.36.135) with that room's remembered id. Reason
     *  names only, never thread content. */
    public static native String nativeReopenDecisionJson(
        String lastThreadId, boolean threadExists);
    public static native long nativeHeartbeatMs();
    /** The run record heartbeat interval in milliseconds: how
     *  often a live run rewrites its record heartbeat and
     *  refreshes its elapsed step display. Declared beside
     *  nativeHeartbeatMs, which serves the telemetry pulse;
     *  this one serves run survival. A return of 0 means the
     *  core named no interval and the shell falls back. */
    public static native long nativeRunHeartbeatMs();
    public static native int nativeMaxTokens();
    /** The harness token estimate for one text: the
     *  estimator the context budgeting code runs on
     *  (characters divided by four, rounding up), exposed
     *  for the Pal editor's live count lines beside each
     *  section cap. A gauge only; the character caps stay
     *  the enforcing limit. */
    public static native long nativeEstimateTokens(String text);
    public static native boolean nativeLastGenerateThought();
    public static native String nativeChooserJson(long totalRamBytes);
    /** Multimodal (0.20.0, see the multimodal config and the
     *  model library): the multimodal settings as one JSON
     *  object, the companion pairing lookup (the model file
     *  name a companion mmproj file pairs with, or ""), and
     *  every local library row (chooser tiers plus the
     *  library-only extras) as JSON. All multimodal logic
     *  lives in Rust; the Java side only moves strings
     *  across this seam. */
    public static native String nativeMultimodalConfigJson();
    /** Set the multimodal master switch and persist the
     *  settings; true when the settings were written. */
    public static native boolean nativeSetMultimodalEnabled(
        boolean enabled);
    public static native String nativeCompanionFor(String fileName,
        String[] existingFileNames);
    public static native String nativeLibraryJson(long totalRamBytes);
    /** Per-model local limits (U5, 0.36.101): the effective
     *  limits record for one local model plus the sheet data
     *  around it (presets, estimate, fit, warnings) as one
     *  JSON object, the validated save of one record into
     *  the settings file, and the last save refusal text
     *  ("" when the last save landed). All limits logic
     *  lives in Rust (pa-config); the shell only renders
     *  the sheet and moves strings across this seam. */
    public static native String nativeLocalLimitsJson(
        String modelId, int cores, long totalRamBytes);
    public static native boolean nativeSaveLocalLimits(
        String modelId, String limitsJson);
    public static native String nativeLocalLimitsError();
    /** Hugging Face hub search (NG12, 0.36.28): the hub
     *  settings as one JSON object, the search URL for a
     *  query, format, sort, and limit, the parsed result
     *  rows for a response body (with the fit estimate
     *  against this phone), and the plain-words refusal
     *  for a hub HTTP status. All hub logic lives in Rust
     *  (pa-model-store); the shell only runs the HTTP call
     *  and renders the rows. Format words are "gguf" and
     *  "safetensors"; sort words are "popular", "trending",
     *  "newest", and "liked". */
    public static native String nativeHubConfigJson();
    public static native String nativeHubSearchUrl(String query,
        String format, String sort, int limit);
    public static native String nativeHubParse(String body,
        String format, long totalRamBytes, String abi);
    public static native String nativeHubErrorForStatus(int status);
    /** Safetensors local models (KG14, 0.36.74): the
     *  settings JSON (switch, supported architectures, the
     *  Performance tab sampling values), the conversion
     *  plan JSON for a copied model folder, and the
     *  conversion itself, which writes a GGUF the local
     *  engine loads. All conversion logic lives in Rust
     *  (pa-model-store); the shell copies the picked folder
     *  and renders the outcome. */
    public static native String nativeSafetensorsConfigJson();
    public static native String nativeSafetensorsPlanJson(String dir);
    public static native String nativeSafetensorsConvertJson(
        String dir, String outPath);
    /** Workspace config documents (NG33, 0.36.49): the
     *  per-workspace harness.json / harness.jsonc document
     *  layered over the app settings, gated by a trust
     *  fingerprint, with secret redaction. The report JSON
     *  is redacted in Rust (pa-workspace-config) before it
     *  crosses this seam; the approve call stores the
     *  current fingerprint and returns the fresh report
     *  with the document in effect. */
    public static native String nativeWorkspaceConfigJson(
        String workspaceDir, String filesDir);
    public static native String nativeWorkspaceConfigApprove(
        String workspaceDir, String filesDir);
    /** Voice (Phase 13 part one, see the voice config, the
     *  recording session, and VoiceConfig): the voice
     *  settings as one JSON object, the device gate verdict
     *  for the shell's measured free RAM, the voice setting
     *  saves (each persists the settings and returns true
     *  when they were written; the road save refuses a road
     *  the core does not recognize and the URL saves refuse
     *  an empty URL), the recording session lifecycle
     *  (start, push little-endian 16-bit PCM frames, stop),
     *  the transcription door calls (transcribe one WAV,
     *  door health), and the speech text prep for a reply.
     *  All voice logic lives in Rust; the Java side only
     *  moves strings and bytes across this seam. */
    public static native String nativeVoiceConfigJson();
    public static native String nativeVoiceGateJson(long freeRamMb);
    public static native boolean nativeSetVoiceEnabled(boolean enabled);
    public static native boolean nativeSetTranscriptionRoad(String road);
    public static native boolean nativeSetTranscriptionUsePublic(
        boolean usePublic);
    public static native boolean nativeSetTranscriptionServerUrl(
        String url);
    public static native boolean nativeSetTranscriptionPublicUrl(
        String url);
    public static native boolean nativeSetSpeechOutEnabled(boolean enabled);
    public static native boolean nativeSetVoiceTtsRate(double rate);
    public static native boolean nativeSetVoiceTtsVoice(String voice);
    /** Set the dictation robustness switch and persist the
     *  settings; true when the settings were written. */
    public static native boolean nativeSetDictationRobustnessEnabled(
        boolean enabled);
    /** The dictation robustness block text from the live
     *  settings when its switch is on, or an empty string
     *  when it is off. ChatRunner appends it to the lead
     *  system entry of a plain chat turn. */
    public static native String nativeDictationBlock();
    /** Filter one completed assistant text through the
     *  harness output rules (Phase 17) read from the live
     *  settings; with a switch off, the text comes back
     *  unchanged. */
    public static native String nativeFilterAssistantText(String text);
    /** Set the output rules master switch (Phase 17) and
     *  persist the settings; false when the save failed. */
    public static native boolean nativeSetOutputRulesEnabled(
        boolean enabled);
    /** Set the no em dash rule switch (Phase 17) and
     *  persist the settings; false when the save failed. */
    public static native boolean nativeSetOutputRuleNoEmDash(
        boolean enabled);
    /** The current output rules master switch, from the
     *  live settings, for the settings screen. */
    public static native boolean nativeOutputRulesEnabled();
    /** The current no em dash rule switch, from the live
     *  settings, for the settings screen. */
    public static native boolean nativeOutputRuleNoEmDash();
    /** The current run checks master switch (Phase 16),
     *  from the live settings, for the Checks screen. */
    public static native boolean nativeChecksEnabled();
    /** Set the run checks master switch and persist the
     *  settings; false when the save failed. */
    public static native boolean nativeSetChecksEnabled(
        boolean enabled);
    /** The current run checks auto-run switch, from the
     *  live settings, for the Checks screen. */
    public static native boolean nativeChecksAutoRun();
    /** Set the run checks auto-run switch and persist
     *  the settings; false when the save failed. */
    public static native boolean nativeSetChecksAutoRun(
        boolean enabled);
    /** The stored run checks fail severity word ("low",
     *  "medium", "high", or "critical"), from the live
     *  settings, for the Checks screen. */
    public static native String nativeChecksFailSeverity();
    /** Set the run checks fail severity and persist the
     *  settings; only "low", "medium", "high", and
     *  "critical" are accepted (case-insensitive, stored
     *  lowercase); false when the value is refused or
     *  the save failed. */
    public static native boolean nativeSetChecksFailSeverity(
        String severity);
    /** The check pack list as one JSON array, each entry
     *  {id, name, blurb, enabled}, for the Checks
     *  screen's pack toggles. */
    public static native String nativeCheckPacksJson();
    /** Set one check pack's toggle and persist the
     *  settings; false when the pack id is unknown or
     *  the save failed. */
    public static native boolean nativeSetCheckPackEnabled(
        String id, boolean enabled);
    /** Today's morning brief (Phase 21 step 2) for the
     *  Assistant home: the shell passes one input JSON
     *  document (now, local date and minutes of day, the
     *  active Pro's name and starters, the run records,
     *  the playbook names) and gets back either
     *  {show:true, date, palName, lines, speechText,
     *  starters, empty} or {show:false, reason}. A stored
     *  brief for today is served as stored; a fresh one
     *  is assembled only once the brief time is crossed. */
    /** Telegram settings (KG27) as one JSON document:
     *  switches, mode, bot username, paired state, and the
     *  named Bot API door. Never the bot token: the token
     *  lives in KeyVault only, under the
     *  telegram_connection record. */
    public static native String nativeTelegramSettingsJson();
    /** Save the non secret Telegram settings from one
     *  JSON document (KG27). A document carrying a token
     *  field is refused whole. */
    public static native boolean nativeTelegramSaveSettingsJson(
        String json);
    /** Validate a bot token against the named door
     *  (KG27): format check, then getMe. The answer
     *  carries the bot id and username or the plain
     *  problem word; the token never appears in it. */
    public static native String nativeTelegramValidateJson(
        String token, String baseUrl);
    /** One pairing scan (KG27): look in the updates at
     *  the offset for the pairing code from a private
     *  account that owns its chat. */
    public static native String nativeTelegramPairScanJson(
        String token, String baseUrl, String code, long offset);
    /** One gateway step (KG27): poll, process, deliver,
     *  with the token handed in from KeyVault. The answer
     *  counts what happened and lists the prompts queued
     *  for the agent path. */
    public static native String nativeTelegramStepJson(
        String token);
    /** The agent path's answer for one queued Telegram
     *  request (KG27): {requestId, text} or
     *  {requestId, error}. */
    public static native boolean nativeTelegramCompleteJson(
        String json);
    /** The gateway store rows for the Telegram screen
     *  (KG27): request ids, status words, previews. */
    public static native String nativeTelegramRequestsJson();
    /** Live Mode settings (parity KG29) as one JSON
     *  document: {enabled, access, speakReplies,
     *  silenceMs, providerId, model, maxTranscriptChars,
     *  maxOutputTokens, speechStartTimeoutMs,
     *  panelEnabled}. */
    public static native String nativeLiveSettingsJson();
    /** Save the Live Mode settings from one JSON
     *  document in the nativeLiveSettingsJson shape;
     *  false when the document or the save is refused. */
    public static native boolean nativeLiveSaveSettingsJson(
        String json);
    /** The Live Mode system prompt and the start_task
     *  schema for one access level (talk, read, or
     *  start_tasks), plus whether a session may start. */
    public static native String nativeLivePromptJson(
        String access);
    /** Format {exchanges} into the one saved Live
     *  transcript message, or parse {text} back into
     *  exchanges. */
    public static native String nativeLiveTranscriptJson(
        String json);
    /** One step of the Live session phase machine:
     *  {session, action, text, reply, failure, speak}
     *  in, the new wire state and a counts-only diag
     *  note out. */
    public static native String nativeLiveSessionJson(
        String json);
    /** The floating panel availability verdict and
     *  plain report from device facts, plus one panel
     *  state step (parity KG29). */
    public static native String nativeLivePanelJson(
        String json);
    /** The voice route for one Live turn (parity
     *  U17): the saved engine and the saved or default
     *  voice, the same for every turn. */
    public static native String nativeLiveVoiceRouteJson(
        String json);
    /** Every snippet in the snippets store (KG33) as
     *  {snippets: [{id, name, body, hint, takesArgument}]},
     *  sorted by name: the Snippets surface's list. */
    public static native String nativeSnippetsListJson();
    /** Create a snippet (blank id) or edit the one
     *  holding id (KG33). Answers {ok:true, id} or
     *  {ok:false, error} with the validation refusal in
     *  plain words. */
    public static native String nativeSnippetsSaveJson(
        String id, String name, String body);
    /** Delete the snippet holding id (KG33); true when
     *  one was removed. */
    public static native boolean nativeSnippetsDelete(String id);
    /** The one snippet expansion the composer send runs
     *  (KG33): a leading slash word naming a snippet
     *  becomes the snippet's body (words after the name
     *  fill its $ARG markers); a word a usable skill owns
     *  and anything else go back exactly as typed. */
    public static native String nativeSnippetsExpand(String text);
    /** The snippets slash list state for the composer
     *  text at the cursor (KG33): {show:false}, or
     *  {show:true, start, end, rows} with the ranked
     *  snippet rows for the slash word being typed. */
    public static native String nativeSnippetsSlashJson(
        String text, int cursor);
    /** The Usage and stats screen's figures (KG44) for
     *  one period: the shell passes one input JSON
     *  document (nowMs, tzOffsetMinutes, period, the
     *  thread records reduced to identity fields plus
     *  message roles and timestamps, and the run
     *  records) and gets back the aggregated report
     *  (sessions, turns, messages, runs, steps, run
     *  time, task budget tokens and estimated cost with
     *  known flags, by-model rows, and the named gaps
     *  for figures our records do not carry). */
    public static native String nativeUsageStatsJson(String inputJson);
    public static native String nativeBriefJson(String inputJson);
    /** The named reassembly action for the morning
     *  brief: assemble a fresh brief from the current
     *  stores and save it over today's. Same answer shape
     *  as nativeBriefJson. */
    public static native String nativeBriefRebuildJson(String inputJson);
    /** Backup and restore (KG41): the Backups screen's
     *  named settings as JSON: {enabled, extension,
     *  prefix, includedNote, exclusionNote}. The notes are
     *  the plain words the screen shows about what a
     *  backup holds and what it never holds. */
    public static native String nativeBackupConfigJson();
    /** Backup and restore (KG41): build one backup
     *  package from the live settings and every chat.
     *  Answers {ok:true, text, chats, messages, stripped}
     *  or {ok:false, error} with a plain refusal. The
     *  package never carries credential fields; stripped
     *  counts the fields left out. */
    public static native String nativeBackupExport(long nowMs);
    /** Backup and restore (KG41): validate a package
     *  text whole and report what a restore would do,
     *  writing nothing. Answers {ok:true, restoredChats,
     *  restoredMessages, skippedChats,
     *  skippedCredentialFields, settingsRestored, report}
     *  or {ok:false, error}. */
    public static native String nativeBackupPreview(String text);
    /** Backup and restore (KG41): validate a package
     *  text whole, then apply it: chats merge (existing
     *  chats are kept, never overwritten) and settings
     *  are replaced. Same answer shape as the preview. */
    public static native String nativeBackupRestore(String text);
    /** The PowerUps checklist (KG42) for the first-run
     *  flow: the shell passes the live capability facts
     *  as one JSON document and gets back
     *  {rows:[{id,title,body,done,verb}], doneCount,
     *  rowCount}. Rows are built from the facts only, in
     *  core/30-first-run. */
    public static native String nativeFirstRunChecklistJson(
        String factsJson);
    /** Whether the named first-run step ("storage",
     *  "restore", or "powerups") is switched on in the
     *  named settings (KG42). */
    public static native boolean nativeFirstRunStepEnabled(
        String step);
    /** The named cap on a picked backup file's display
     *  name on the restore step (KG42). */
    public static native long nativeFirstRunRestoreNameMaxChars();
    /** The named beat, in milliseconds, before the
     *  storage step advances on its own after the
     *  all-files grant lands (KG42). */
    public static native long nativeFirstRunStorageAdvanceDelayMs();
    /** Settle one server return package (Phase 14 step 3)
     *  into the phone thread that started its run. The
     *  answer is a receipt {outcome, reason, artifacts,
     *  artifactBytes, wireBytes, event}: the returned
     *  turn is appended once per run, a missing thread
     *  and a failed or partial return settle as recorded
     *  outcomes with the reason in plain words in the
     *  thread where a thread exists. */
    public static native String nativeServerReturnSettleJson(
        String wireJson);
    /** Set the morning brief switch (Phase 21 step 2)
     *  and persist the settings; false when the save
     *  failed. */
    public static native boolean nativeSetAssistantBriefEnabled(
        boolean enabled);
    /** The current morning brief switch, from the live
     *  settings, for the settings screen. */
    public static native boolean nativeAssistantBriefEnabled();
    /** The current morning brief time setting, as its
     *  stored "HH:MM" text. */
    public static native String nativeAssistantBriefTime();
    /** Set the morning brief time and persist the
     *  settings; a value that does not parse as "HH:MM"
     *  is refused and false comes back. */
    public static native boolean nativeSetAssistantBriefTime(
        String time);
    /** Extract the text of one PDF document (documents
     *  module, core/27-documents): classify, extract,
     *  and OCR any page that needs it when a models dir
     *  holding both OCR model files is given. Answers a
     *  JSON object: {ok, class, text, pages, ocrPages}
     *  or {ok:false, reason} with a plain reason the
     *  shell can show verbatim. A null password means
     *  no password; a null models dir means no OCR. */
    public static native String nativeExtractDocumentText(byte[] bytes,
        String passwordOrNull, String ocrModelsDirOrNull);
    /** Write one PDF from a structured spec JSON
     *  (documents module, core/27-documents) to
     *  outPath, using the live settings write defaults.
     *  Answers {ok, bytes} or {ok:false, reason}. */
    public static native String nativeWritePdf(String specJson,
        String outPath);
    /** The documents settings the shell needs, as one
     *  JSON object: the master switch, the import byte
     *  cap, and the two OCR models (download URL, on
     *  disk file name, sha256 pin). OcrModels reads it
     *  to fetch the models in the background. */
    public static native String nativeDocumentsConfigJson();
    /** Run OCR over one image, a document photo, with
     *  the models in ocrModelsDir (documents module).
     *  Answers {ok, text} or {ok:false, reason} with a
     *  plain reason the shell can show verbatim. */
    public static native String nativeOcrImage(byte[] bytes,
        String ocrModelsDir);
    /** The image text settings (KG28, core/33-image-text),
     *  as one JSON object: {enabled, maxEdge,
     *  cacheDirName}. */
    public static native String nativeImageTextSettingsJson();
    /** Save the Read text in images switch from one JSON
     *  document: {enabled}. */
    public static native boolean nativeImageTextSaveSettingsJson(
        String json);
    /** Read one image's text on the device (KG28): the
     *  cache beside the image answers first, on a miss
     *  the documents OCR engine reads the file. Input
     *  JSON: {name, caption, imagePath, imagesDir,
     *  modelsDir}. Answers {ok, text, block, cached,
     *  chars} or {ok:false, reason}. */
    public static native String nativeImageTextReadJson(
        String docJson);
    /** The view_image_ocr tool wire (KG28). Input JSON:
     *  {image, imagesDir, modelsDir}. Answers {ok, text,
     *  proof}. */
    public static native String nativeViewImageOcrJson(
        String docJson);
    public static native String nativeVoiceSessionStartJson();
    public static native String nativeVoiceSessionPushJson(byte[] pcmLe16);
    public static native String nativeVoiceSessionStopJson();
    public static native String nativeVoiceTranscribeJson(String wavPath,
        String doorAuth);
    public static native String nativeVoiceDoorHealthJson(String doorAuth);
    public static native String nativeVoiceWerGradeJson(String referenceText,
        String transcriptText);
    public static native String nativeVoiceSpeakTextJson(String replyText);
    /** Chat thread store (see ChatStore): summaries JSON, one
     *  thread's full JSON, save, and delete. */
    public static native String nativeListThreads();
    public static native String nativeListProjects();
    public static native boolean nativeCreateProject(String id, String name, long nowMs);
    public static native boolean nativeRenameProject(String id, String name, long nowMs);
    public static native boolean nativeDeleteProject(String id);
    public static native boolean nativeCreateFolder(String projectId, String folderId, String name, long nowMs);
    public static native boolean nativeRenameFolder(String projectId, String folderId, String name, long nowMs);
    public static native boolean nativeDeleteFolder(String projectId, String folderId);
    public static native String nativeForkThread(String parentId, int targetIndex, String newId, long nowMs);
    public static native String nativeLoadThread(String id);
    public static native String nativePrepareMessageEdit(
        String threadJson, int index, String newText);
    public static native boolean nativeSaveThread(String json);
    public static native boolean nativeDeleteThread(String id);
    /** Chat search (see ChatSearch): message hits across the
     *  given thread ids as a JSON array, word-prefix matching
     *  or fuzzy substring when fuzzy is set, newest first. */
    public static native String nativeSearchMessages(String query,
        boolean fuzzy, String idsJson, int limit);
    /** Saved answers store (see SavedStore): all records as a
     *  JSON array, upsert one record, delete one record. */
    public static native String nativeListSaved();
    public static native boolean nativeSaveSaved(String json);
    public static native boolean nativeDeleteSaved(String id);
    /** Answer versions store (KG3, see AnswerVersions): one
     *  turn's version records as a JSON array, upsert one
     *  record, archive one replaced answer (with the cap
     *  prune), mark one record current, drop a thread's
     *  records, and the KG3 named settings as JSON. */
    public static native String nativeListAnswerVersions(
        String threadId, long groupKey);
    public static native boolean nativeSaveAnswerVersion(String json);
    public static native boolean nativeArchiveAnswerVersion(String json);
    public static native boolean nativeSetCurrentAnswerVersion(String id);
    public static native boolean nativeDeleteAnswerVersions(String threadId);
    public static native String nativeAnswerVersionsConfigJson();
    /** Pals state (see Pals): the full state JSON (built-ins,
     *  user Pals, active id, and each Pal's effective
     *  strictness computed in the core from the ladder rung
     *  passed here), and saving the user Pals plus the active
     *  id from that same shape. */
    public static native String nativePalsData(int ladderRung);
    public static native boolean nativeSavePalsData(String json);
    /** Crews (Phase 22): the full Crews state JSON, the
     *  save for it, and the mention policy seams
     *  (0.36.138): the who-speaks plan for one message
     *  and the crew table rules prompt block. */
    public static native String nativeCrewsData();
    public static native boolean nativeSaveCrewsData(String json);
    public static native String nativeCrewMentionPlan(
        String crewJson, String libraryJson, String text,
        String authorId);
    public static native String nativeCrewRulesBlock(
        String crewJson, String speakerId);
    public static native String nativeCrewConfigJson();
    public static native String nativeResolveSelection(String savedFileName);
    public static native String nativeDownload(String url, String fileName,
        long expectedBytes, ProgressCallback cb);
    public static native String nativeFetchUpdateInfo(int currentVersionCode);
    /** The foreground update check cadence and the release
     *  link base, as one JSON object from the named settings
     *  (update_foreground_*, update_release_base_url). */
    public static native String nativeUpdateForegroundJson();
    /** The configured update feed URL (the feed_url setting),
     *  so surfaces can name the door the check actually uses. */
    public static native String nativeFeedUrl();
    /** Marketplace (KG34): the catalog door and fetch
     *  settings from the named marketplace_* settings. */
    public static native String nativeMarketplaceConfigJson();
    /** Marketplace: parse a fetched catalog document and
     *  answer its listings with installed state. */
    public static native String nativeMarketplaceCatalogJson(String catalogText);
    /** Marketplace: land one listing's bundle (its
     *  SKILL.md text) through the one skill store, with
     *  its pin and install record. */
    public static native String nativeMarketplaceInstallJson(String listingJson,
        String bundleText);
    /** Marketplace: remove one installed listing back
     *  out through the same store. */
    public static native String nativeMarketplaceRemoveJson(String listingJson);
    public static native String nativeDownloadUpdate(String apkUrl,
        long expectedBytes, int versionCode, ProgressCallback cb);
    /** Ask the in-flight update download to pause at the
     *  next buffer boundary (0.36.111). The download returns
     *  the paused sentinel from nativeDownloadUpdate and the
     *  part file stays as the resume point. A fresh
     *  nativeDownloadUpdate call clears the request first. */
    public static native void nativeUpdateRequestPause();
    /** The background update download service configuration
     *  (0.36.112), as one JSON object from the named settings
     *  (update_download_*), read by UpdateDownloadService. */
    public static native String nativeUpdateDownloadServiceJson();
    /** The update download notification text for one
     *  progress reading, worded by core/29-update-download
     *  so the notification and the card agree. */
    public static native String nativeUpdateDownloadNotification(
        String phase, String versionName, long doneBytes, long totalBytes);
    /** External provider data layer (see ProviderPresets,
     *  ProviderStore, KeyVault): preset and config JSON, request
     *  building, streaming decode, model list parsing, error
     *  classification, secret redaction, and base URL checks. All
     *  provider logic lives in Rust; the Java side only moves
     *  strings and bytes across this seam. */
    public static native String nativeProviderPresetsJson();
    public static native String nativeProviderConfigJson();
    /** U4 providers list order: the order caps, the apply
     *  step (ids plus the stored order in, display order out),
     *  and one move step (the answer is the new order to
     *  persist). All order logic lives in Rust
     *  (provider_order); the Java side only persists. */
    public static native String nativeProviderOrderConfigJson();
    public static native String nativeProviderOrderApplyJson(
        String idsJson, String orderJson);
    public static native String nativeProviderOrderMoveJson(
        String orderJson, String availableJson, String visibleJson,
        String id, int direction);
    public static native String nativeProviderBuildRequestJson(
        String messagesJson, String model, int maxTokens,
        String thinkingPatchJson, String mappingPatchJson);
    public static native String nativeProviderBuildWireRequestJson(
        String messagesJson, String model, int maxTokens,
        String toolsJson, String wireToken,
        String thinkingPatchJson, String mappingPatchJson);
    /** NG10 thinking ladder: the reported reasoning facts of
     *  one /models answer, and the one resolve seam both the
     *  picker and the request path use. All thinking logic
     *  lives in Rust; the Java side only moves strings
     *  across this seam. */
    public static native String nativeProviderReportedModelsJson(
        String body, boolean gemini);
    public static native String nativeProviderThinkingJson(
        String baseUrl, String modelId, String wireToken,
        String storedLevel, String liveJson, int maxTokens,
        boolean local, String providerId,
        String customLevelsJson);
    /** NG10 R5 custom reasoning: the config key for one
     *  door and model, the editor's open data, the
     *  per-level preview, the save validation, and the
     *  global config store's put and delete. */
    public static native String nativeReasoningConfigKey(
        String providerId, String baseUrl, String modelId,
        String wireToken);
    public static native String nativeReasoningEditorJson(
        String providerId, String baseUrl, String modelId,
        String wireToken, String liveJson, boolean local);
    public static native String nativeReasoningPreviewJson(
        String baseUrl, String modelId, String wireToken,
        String liveJson, boolean local, String levelsJson,
        String mapping, String levelName);
    public static native String nativeReasoningValidateJson(
        String baseUrl, String modelId, String wireToken,
        String liveJson, boolean local, String levelsJson,
        String mapping);
    public static native boolean nativeReasoningConfigPut(
        String key, String levelsJson, String mapping);
    public static native boolean nativeReasoningConfigDelete(
        String key);
    public static native long nativeProviderStreamNew();
    public static native long nativeProviderStreamNewWire(
        String wireToken);
    public static native String nativeProviderStreamFeed(long handle,
        byte[] chunk);
    public static native boolean nativeProviderStreamThought(long handle);
    public static native String nativeProviderStreamUsageJson(long handle);
    public static native String nativeProviderStreamToolCallsJson(
        long handle);
    public static native String nativeProviderStreamFinish(long handle);
    public static native void nativeProviderStreamFree(long handle);
    /** KG18 stream stall guard: arm the guard on a stream
     *  session for one door, with the windows resolved from
     *  the named settings. `who` names who went quiet in
     *  the plain-words cause (the model or provider). */
    public static native void nativeStreamStallArm(long handle,
        String baseUrl, boolean thinking, String who, long nowMs);
    /** KG18: feed bytes read at `nowMs` (monotonic), so the
     *  stall guard sees the proof of life. Same visible
     *  text answer as nativeProviderStreamFeed. */
    public static native String nativeProviderStreamFeedAt(long handle,
        byte[] chunk, long nowMs);
    /** KG18: the watchdog's question for one session, as
     *  {"fired":true,"message":..,"plain":..} when the
     *  guard fired, or "" while the stream is alive. */
    public static native String nativeStreamStallCheckJson(long handle,
        long nowMs);
    public static native String nativeProviderModelsJson(String body);
    public static native String nativeProviderClassifyJson(int status,
        String body);
    /** Key pool (KG8, see KeyPoolStore in the shell): the
     *  pool validation verdict for one pool JSON (empty
     *  string when the pool is well formed), the rotation
     *  start index for one request, and whether a failure
     *  may advance to the next key. Values never appear in
     *  any verdict. */
    public static native String nativeKeyPoolValidateJson(
        String poolJson);
    public static native int nativeKeyPoolStartIndex(
        String providerId, int enabledCount, boolean rotate);
    public static native boolean nativeKeyPoolCanRotate(int status,
        String errorCode);
    /** NG14 retry facts for one HTTP failure: status,
     *  Retry-After (header first, then body keys), the
     *  failure's retryable flag, and the free-limit
     *  normalization, as one JSON object. */
    public static native String nativeProviderRetryJson(int status,
        String body, String retryAfterHeader, long nowMs);
    /** KG9 custom provider headers and per-provider proxy:
     *  validation, normalization, the editable rule, and the
     *  inherit-fallback resolve, all in the core. The JSON
     *  crossing this seam can carry secrets (header values,
     *  the proxy password); it goes only between the
     *  KeyVault, this seam, and the network layer, and is
     *  never logged. */
    public static native String nativeProviderHeadersValidate(
        String headersJson);
    public static native String nativeProviderHeadersNormalizedJson(
        String headersJson);
    public static native boolean nativeProviderHeadersEditable(
        String presetId, String baseUrl);
    public static native String nativeProviderProxyValidate(
        String proxyJson);
    public static native String nativeProviderProxyResolveJson(
        String perProviderJson, String globalJson);
    public static native String nativeRedact(String text, String secret);
    public static native String nativeProviderUrlCheckJson(String baseUrl);
    /** Harness pool (NG9, see HarnessPool in the shell): the
     *  pooled free provider behind the harness preset. Pool
     *  JSON, the Kilo free list filter, route lookup, model
     *  sanitize and the Zen gate, the wire probe plan and
     *  reply rule, wire pin names and tokens, the per-wire
     *  Zen URL, and the OpenCode brand check. All pool logic
     *  lives in Rust; the Java side only moves strings
     *  across this seam. */
    public static native String nativeHarnessFallbackPoolJson();
    public static native String nativeHarnessPoolJson(String storedTag,
        String storedIdsJson);
    public static native String nativeHarnessKiloFilterJson(String body);
    public static native String nativeHarnessRouteJson(String poolJson,
        String modelId);
    public static native String nativeHarnessSanitize(String poolJson,
        String customIdsJson, String savedModel);
    public static native String nativeHarnessZenGateJson(String poolJson,
        String customIdsJson, String modelId);
    public static native String nativeHarnessCardJson(String poolJson,
        boolean cardEnabled, boolean isActive);
    public static native String nativeHarnessProbePlanJson(String modelId);
    public static native boolean nativeHarnessProbeAccepts(int status,
        String body);
    public static native String nativeHarnessWireToken(String pinName);
    public static native String nativeHarnessPinName(String wireToken);
    public static native String nativeHarnessZenUrlJson(String wireToken);
    public static native boolean nativeHarnessBranded(String presetId,
        String baseUrl, String name);
    /** Provider router decision layer (see RouterSession use in
     *  the chat send path): config JSON, session begin returning
     *  a handle plus the first decision, outcome reports that
     *  return the next decision, and session end. All routing
     *  logic lives in Rust; the Java side only moves strings
     *  across this seam and acts on the decision it gets back. */
    public static native String nativeRouterConfigJson();
    public static native String nativeRouterBegin(String candidatesJson,
        long estimateTokens, int localWindowTokens, String warmProviderId);
    public static native String nativeRouterReport(long handle,
        String outcomeJson);
    public static native void nativeRouterEnd(long handle);
    /** Configurable fallback chains (KG11): the user's own
     *  chain from the live settings as one JSON object
     *  (switch, targets in order, bounds, card labels), and
     *  the save seam. The save validates the chain in Rust
     *  first: an invalid chain is refused, nothing is
     *  written, and the answer is false. All chain logic
     *  lives in Rust; the Java side only moves strings
     *  across this seam. */
    public static native String nativeRouterChainJson();
    public static native boolean nativeSetRouterFallbackChain(
        String chainJson);
    /** Agent loop (see the Phase 5 run path): session begin
     *  returning a handle plus the first action, outcome and
     *  compaction reports and commands that each return the
     *  next action, the begin-time context assembly report,
     *  and session end. All agent logic lives in Rust; the
     *  Java side only moves strings across this seam and
     *  acts on the action it gets back. */
    public static native String nativeAgentBegin(String beginJson);
    public static native String nativeAgentReport(long handle,
        String outcomeJson);
    public static native String nativeAgentReportCompaction(long handle,
        String outcomeJson);
    public static native String nativeAgentCommand(long handle,
        String commandJson);
    public static native String nativeAgentAssembly(long handle);
    public static native void nativeAgentEnd(long handle);
    /** The agent loop's standing settings from the Rust
     *  config as one JSON object (see ContextSheet's
     *  Recovery tab, which reads its compaction rule rows
     *  from it). No session handle: these are the loaded
     *  settings, not one run's state. */
    public static native String nativeAgentConfigJson();
    /** Run stop for workspace tool steps (KG17): sets the
     *  workspace run cancel latch in the core, so a stop
     *  that lands while a tool step (above all a Bash
     *  command) is running cuts that step mid run instead
     *  of waiting for it to finish. Called by
     *  ChatEngine.cancelStep beside the provider cancel. */
    public static native void nativeRequestRunCancel();
    /** Plain-chat compaction (U9, see PlainChatCompactor):
     *  start checks one plain history against one window
     *  and returns the first step JSON, report feeds one
     *  summary call outcome back and returns the next
     *  step, end drops a plan unsettled, and the local
     *  prompt packer turns a history into the local
     *  provider's system plus prompt. All compaction logic
     *  lives in Rust; the Java side only drives the
     *  summary calls and acts on the step it gets back. */
    public static native String nativePlainCompactStart(
        String historyJson, long windowTokens);
    public static native String nativePlainCompactReport(long handle,
        boolean ok, String text, String finishReason,
        boolean hasToolCalls);
    public static native void nativePlainCompactEnd(long handle);
    public static native String nativePlainLocalPrompt(String historyJson);
    /** The read_tool_output tool definition (history
     *  hygiene) as a tools array JSON; the agent session
     *  executes that tool itself against stored history. */
    public static native String nativeReadToolOutputToolsJson();
    /** Model catalog (see Catalog, CatalogStore): config JSON,
     *  cache load returning the installed model count (or -1
     *  when the body does not parse, keeping the catalog that
     *  was serving), one model's facts JSON, search hits JSON,
     *  and a cost estimate. All catalog logic lives in Rust;
     *  the Java side only moves strings across this seam. */
    /** GitHub connector (see GithubActivity and
     *  GithubSignInSheet): Device Flow sign-in, a health check
     *  for a stored token, and the read tool definitions the
     *  agent loop offers when a run mentions GitHub. All GitHub
     *  HTTP and OAuth logic lives in Rust; the Java side only
     *  moves strings across this seam. Tokens cross this seam
     *  only into KeyVault or into the agent begin JSON, and are
     *  never logged and never shown. */
    public static native String nativeGithubRequestCode();
    public static native String nativeGithubPoll(String deviceCode);
    public static native String nativeGithubHealth(String token);
    public static native String nativeGithubToolsJson();
    /** GitHub workspace (NG28, see GithubWorkspaceActivity):
     *  one action entry for the import, connect, inspect,
     *  and publish flow. The argument is an action JSON
     *  naming the action and its fields; the reply is a
     *  result JSON with "ok" and either the action's data
     *  or a plain-words "error". All git and API logic
     *  lives in Rust (pa-github-workspace); the token
     *  crosses this seam only into the API calls that need
     *  it, and is never logged and never shown. */
    public static native String nativeGithubWorkspace(String actionJson,
        String token);
    /** GitHub toolchain provisioning (NG29, see
     *  GithubProvisioning): materialize the signed-in
     *  token into the toolchain files, or remove them
     *  when the token is empty. The token crosses this
     *  seam only into the provisioned 0600 files; it is
     *  never logged and never rides the reply JSON. */
    public static native String nativeGithubProvision(String token);
    /** The Linux environment's live status (0.36.140,
     *  environment series part A): the state word, the
     *  installed and broken package names, the prefix's
     *  true size on disk, and the set readiness flags,
     *  read from the marker, the file records, and the
     *  tree in core/38-linux-env. */
    public static native String nativeLinuxEnvStatusJson();
    /** Search the Termux repository index through the
     *  environment backend (0.36.140): a JSON array of
     *  {name, version, description, size, installed},
     *  the original's ranking, capped at 25. */
    public static native String nativeLinuxEnvSearchJson(
        String query);
    /** Install one environment set through the one
     *  install routine (0.36.140): the set word is
     *  "core", "full", or a comma separated list of
     *  package names. Blocking; callers run it off the
     *  UI thread and poll nativeLinuxEnvProgressJson
     *  while it runs. Answers {ok, detail, event}. */
    public static native String nativeLinuxEnvInstallJson(
        String set);
    /** The update road (0.36.140): un-mark the broken
     *  packages and install the full set plus them.
     *  Blocking, same progress snapshot and answer
     *  shape as nativeLinuxEnvInstallJson. */
    public static native String nativeLinuxEnvUpdateJson();
    /** The latest install progress snapshot
     *  (0.36.140): {phase, requested, packages,
     *  completed, current_package, downloaded_bytes,
     *  total_bytes}, or {phase:"IDLE"} before any
     *  install has run in this process. */
    public static native String nativeLinuxEnvProgressJson();
    /** Run the start-of-app repair pass now (0.36.140):
     *  relinks, re-patches, reinstalls the broken.
     *  Returns the summary sentence, or "" when
     *  nothing changed. */
    public static native String nativeLinuxEnvRepair();
    /** Remove the whole Linux environment tree
     *  (0.36.140). Answers {ok, detail}. */
    public static native String nativeLinuxEnvUninstallJson();
    /** Whether a run has raised an environment request
     *  the conversation screen has not answered yet
     *  (0.36.140): {pending:bool}. */
    public static native String nativeLinuxEnvRequestJson();
    /** Clear the standing environment request
     *  (0.36.140): the user tapped Not now on the
     *  card. */
    public static native void nativeLinuxEnvRequestDismiss();
    /** The shell-tier deploy plan (0.36.143,
     *  environment series part C): stages the prefix
     *  and answers {state, tag, check_script,
     *  deploy_script, auth_script} for the shell to
     *  run through the privilege bridge, or
     *  {state:"not_installed"|"disabled"|"failed"}.
     *  The plan carries a credential inside the auth
     *  script by construction: it is never logged and
     *  never shown. Blocking (staging packs the tree);
     *  callers run it off the UI thread. */
    public static native String nativeLinuxEnvDeployPlanJson();
    /** The personal access token fallback road (0.36.46,
     *  NG30): validates a pasted token against the API and
     *  returns who it belongs to; the shell stores it in
     *  KeyVault only after an ok answer. */
    public static native String nativeGithubConnectPat(String token);
    /** Refresh redemption with rotation (0.36.46, NG30):
     *  trades the stored refresh token for a fresh token
     *  pair; the shell replaces the stored pair on done. */
    public static native String nativeGithubRefresh(String refreshToken);
    /** GitLab connector (see GitlabActivity and
     *  GitlabSignInSheet): Device Flow sign-in against the
     *  base address in the shell preference (gitlab.com or a
     *  self-hosted instance), a health check for a stored
     *  token, and the read tool definitions. Reply JSON
     *  mirrors the GitHub shapes; the request-code reply can
     *  carry "no_client_id":true when this build has no
     *  GitLab app ID yet. All GitLab HTTP and OAuth logic
     *  lives in Rust; tokens cross this seam only into
     *  KeyVault or into the agent begin JSON. */
    public static native String nativeGitlabRequestCode(String baseUrl);
    public static native String nativeGitlabPoll(String deviceCode,
        String baseUrl);
    public static native String nativeGitlabHealth(String token,
        String baseUrl);
    public static native String nativeGitlabToolsJson();
    /** Refresh redemption with rotation (0.36.105, the
     *  GitLab half of U23): trades the stored refresh
     *  token at the token endpoint built from the base
     *  address for a fresh token pair; the shell replaces
     *  the stored pair on done. */
    public static native String nativeGitlabRefresh(String refreshToken,
        String baseUrl);
    /** Forgejo connector (see ForgejoActivity): PKCE
     *  challenge building, code exchange and refresh for the
     *  browser sign-in door, a health check for a stored
     *  token (either door), and the read tool definitions
     *  for the Forgejo, Gitea, and Codeberg family. All HTTP
     *  and OAuth logic lives in Rust; tokens cross this
     *  seam only into KeyVault or into the agent begin
     *  JSON. */
    public static native String nativeForgejoChallenge(String verifier);
    public static native String nativeForgejoExchange(String instanceUrl,
        String code, String verifier, String clientId);
    public static native String nativeForgejoRefresh(String instanceUrl,
        String refreshToken, String clientId);
    public static native String nativeForgejoHealth(String token,
        String instanceUrl);
    public static native String nativeForgejoToolsJson();
    /** The Forgejo OAuth setup check: pure, no network;
     *  says whether the browser sign-in can start and
     *  what is missing when it cannot. */
    public static native String nativeForgejoSetup(String instanceUrl,
        String clientId);
    /** Bitbucket connector (see BitbucketActivity): a
     *  health check for an Atlassian API token plus the
     *  account email, and the read tool definitions. There
     *  is no OAuth door: Bitbucket's flow needs a consumer
     *  secret, which this app does not hold. */
    public static native String nativeBitbucketHealth(String email,
        String token);
    public static native String nativeBitbucketToolsJson();
    /** Azure DevOps connector (see AzureActivity): a health
     *  check for a personal access token plus the
     *  organization name, and the read tool definitions. */
    public static native String nativeAzureHealth(String token,
        String org);
    public static native String nativeAzureToolsJson();
    /** SourceHut connector (see SourcehutActivity): a
     *  health check for a personal access token, and the
     *  read tool definitions (profile and git repositories
     *  only). */
    public static native String nativeSourcehutHealth(String token);
    public static native String nativeSourcehutToolsJson();

    // ChatGPT subscription provider (KG7, module
    // 30-provider-chatgpt). The store JSON these calls
    // carry holds the rotating credentials; it lives
    // only in the KeyVault and is never logged.
    public static native String nativeChatgptBeginSignIn(
        String storeJson, String redirectUri,
        String reconnectProviderId);
    public static native String nativeChatgptValidateCallback(
        String callbackUrl, String state,
        String reconnectClientId);
    public static native String nativeChatgptFinishSignIn(
        String storeJson, String redirectUri,
        String callbackUrl, String state, String nonce,
        String verifier, String reconnectProviderId);
    public static native String nativeChatgptAccountsJson(
        String storeJson);
    public static native String nativeChatgptDismissWelcome(
        String storeJson);
    public static native String nativeChatgptRefreshModels(
        String storeJson, String providerId);
    public static native String nativeChatgptSelectAccount(
        String storeJson, String providerId,
        String currentModel);
    public static native String nativeChatgptAccessToken(
        String storeJson, String providerId, boolean force);
    public static native String nativeChatgptSignOut(
        String storeJson, String providerId);
    public static native String nativeChatgptShapeBody(
        String baseBodyJson, String effort, String replayJson,
        boolean hasNativeState);
    public static native String nativeChatgptCheckNewerModels(
        String storeJson, String providerId);
    /** Chat tools (Phase 6, see ToolHost and the tools
     *  toggle sheet): register the shell's ToolHost for the
     *  phone-side tools, read the toggle-filtered chat tool
     *  definitions, read and save the tool settings sheet
     *  JSON, build the local-brain tool grammar from a tools
     *  array, and parse one local reply as a tool call
     *  envelope. All tool logic lives in Rust; the Java side
     *  only moves strings across this seam and runs the
     *  Android intents through ToolHost. */
    public static native void nativeRegisterToolHost(Object host);
    public static native String nativeChatToolsJson();
    /** The truthful capability line for one run
     *  (0.36.63), built in the core from the tool
     *  families actually installed for the run and the
     *  live availability flags, all carried in one JSON
     *  object: {"families": [names], "perception_available":
     *  bool, "actions_available": bool,
     *  "virtual_display_available": bool}. ChatRunner
     *  calls it with no families for a plain chat turn,
     *  whose real tool set in that turn is none. */
    public static native String nativeCapabilityLine(String json);
    public static native String nativeToolSettingsJson();
    public static native boolean nativeSaveToolSettings(String json);
    /** Custom settings sections (NG31): the list and caps
     *  as JSON, a validated bulk apply, create and delete,
     *  and the keyed get, set, and remove access the
     *  Settings surface and the agent settings tools use. */
    public static native String nativeCustomSectionsJson();
    public static native boolean nativeCustomSectionsApplyJson(String json);
    public static native String nativeCustomSectionCreate(String name, String icon);
    public static native boolean nativeCustomSectionDelete(String id);
    public static native String nativeCustomSettingGet(String sectionId, String key);
    public static native boolean nativeCustomSettingSet(String sectionId, String key, String value);
    public static native boolean nativeCustomSettingRemove(String sectionId, String key);
    /** Model visibility (KG10): the state and labels as
     *  JSON, one provider's visible set save, one
     *  provider's reset, and the ensure-visible wire the
     *  custom model add path uses. */
    public static native String nativeModelVisibilityJson();
    public static native boolean nativeModelVisibilitySave(String providerId, String modelIdsJson);
    public static native boolean nativeModelVisibilityRemove(String providerId);
    public static native boolean nativeModelVisibilityEnsure(String providerId, String modelId);
    public static native String nativeToolGrammar(String toolsJson);
    public static native String nativeParseToolCall(String text);
    /** Workspace tools (0.36.0, see the workspace tools
     *  toggle sheet in ToolsActivity): read the
     *  toggle-filtered workspace tool definitions (the
     *  file and shell tools that work inside the app
     *  workspace folder), read the workspace settings
     *  sheet JSON, save the workspace settings, and read
     *  the workspace snapshot JSON (the bounded count
     *  and one-line statement of what is in the
     *  workspace, stated before a run). All
     *  workspace logic lives in Rust; the Java side only
     *  moves strings across this seam. */
    /** Settings tools (NG32, 0.36.48): read the
     *  toggle-filtered settings tool definitions (the
     *  find and change tools over the agent settings
     *  catalog), read the catalog JSON itself, read the
     *  settings tools settings sheet JSON, and save that
     *  sheet. All settings tools logic lives in Rust;
     *  the Java side only moves strings across this
     *  seam. */
    /** Transfer tools (KG23, 0.36.83): read the
     *  toggle-filtered transfer tool definitions (FTP
     *  and SFTP sync, the FTP share server, and remote
     *  workspaces), read the transfer settings sheet
     *  JSON, and save that sheet. The sheet never
     *  carries a credential or a saved profile. All
     *  transfer logic lives in Rust; the Java side only
     *  moves strings across this seam. */
    public static native String nativeTransferToolsJson();
    public static native String nativeTransferSettingsJson();
    public static native boolean nativeSaveTransferSettings(
        String json);
    public static native String nativeSubagentToolsJson();
    public static native String nativeSubagentSettingsJson();
    public static native boolean nativeSaveSubagentSettings(
        String json);
    public static native String nativeSubagentRunsJson();
    public static native String nativeSettingsToolsJson();
    /** Settings search depth (KG40, 0.36.96): the named
     *  config values the settings search index and the
     *  anchor landing run on (deep index switch, highlight
     *  duration, scroll margin, tint strength, settle
     *  attempts), as one JSON object. */
    public static native String nativeSettingsSearchConfigJson();
    public static native String nativeSettingsCatalogJson();
    public static native String nativeSettingsToolsSettingsJson();
    public static native boolean nativeSaveSettingsToolsSettings(
        String json);
    public static native String nativeBrowserToolsJson();
    public static native String nativeBrowserSettingsJson();
    public static native boolean nativeSaveBrowserSettings(
        String json);
    /** MCP client (0.36.81, see McpActivity and the
     *  Connected tools settings row): read the configured
     *  servers with their live statuses as one JSON
     *  object, add servers from a pasted definition,
     *  remove one, flip one's switch, and run one server's
     *  explicit Test probe (connect, discover, report,
     *  disconnect), plus the discovered set's tool
     *  definitions. All MCP logic lives in Rust
     *  (pa-mcp-client); the Java side only moves strings
     *  across this seam. A paste can carry header values,
     *  so it is never logged. */
    public static native String nativeMcpServersJson();
    public static native String nativeMcpAddJson(
        String paste);
    public static native String nativeMcpRemoveJson(
        String name);
    public static native String nativeMcpSetEnabled(
        String name, boolean enabled);
    public static native String nativeMcpTestJson(
        String name);
    public static native String nativeMcpToolsJson();
    /** Git tools (KG22, 0.36.82): read the
     *  toggle-filtered local git tool definitions and
     *  the git settings sheet JSON. All git tools logic
     *  lives in Rust; the Java side only moves strings
     *  across this seam. */
    public static native String nativeGitToolsJson();
    public static native String nativeGitSettingsJson();
    public static native boolean nativeSaveGitSettings(
        String json);
    /** Shell tools (KG22, 0.36.82): read the
     *  toggle-filtered shell tools remainder
     *  definitions and the shell settings sheet JSON.
     *  All shell tools logic lives in Rust. */
    public static native String nativeShellToolsJson();
    public static native String nativeShellSettingsJson();
    public static native boolean nativeSaveShellSettings(
        String json);
    public static native String nativeWorkspaceToolsJson();
    public static native String nativeEnvDiagToolsJson();
    public static native String nativeEnvDiagStatus();
    public static native String nativeEnvDiagDoctor();
    public static native String nativeWorkspaceSettingsJson();
    public static native String nativeWorkspaceSnapshotJson();
    public static native boolean nativeSaveWorkspaceSettings(
        String json);
    /** Approvals (Phase 7, see ApprovalsActivity and the
     *  permissions sheet): read the approvals settings as
     *  one JSON object, save a partial approvals settings
     *  object, read the tiers and standing state JSON the
     *  approvals screens render, classify a JSON array of
     *  package names to tier words, and run one approvals
     *  command (set_override, clear_override,
     *  revoke_standing) returning {"ok","note"}. All
     *  approvals logic lives in Rust (pa-approvals); the
     *  Java side only moves strings across this seam. */
    public static native String nativeApprovalsJson();
    public static native boolean nativeSaveApprovalsJson(String json);
    public static native String nativeApprovalsStateJson();
    public static native String nativeClassifyAppsJson(String packagesJson);
    public static native String nativeApprovalsCommand(String commandJson);
    /** Drafts held for a tap (Phase 21 step 4, see
     *  DraftsActivity): read the drafts surface JSON
     *  (switch, label, empty text, open count, and every
     *  draft) and run one drafts command (hold, edit,
     *  discard, approve, finish) returning its result
     *  JSON. All drafts logic lives in Rust (pa-drafts);
     *  approval of a draft runs through pa-approvals in
     *  the core, never around it. The Java side only
     *  moves strings across this seam. */
    public static native String nativeDraftsJson();
    public static native String nativeDraftsCommand(String commandJson);
    /** Device link (Phase 14, the connection release,
     *  see DevicesActivity): read the Devices sheet JSON
     *  for one filter and search text (switch, title,
     *  pairing hint, counts, and the rows: filters,
     *  devices with their real connection states, the
     *  honest empty row, one connect row) and run one
     *  device link command (pair, remove, line_open,
     *  line_drop, note_handoff, note_settled,
     *  reconnect_failed, reconnected, start_run)
     *  returning its result JSON. All device link logic
     *  lives in Rust (pa-device-link); pairing material
     *  never appears in a result. The Java side only
     *  moves strings across this seam. */
    public static native String nativeDeviceLinkSheetJson(String filter, String search);
    public static native String nativeDeviceLinkCommand(String commandJson);
    /** Perception (Phase 8, see the perception settings
     *  sheet and the accessibility service): read the
     *  toggle-filtered perception tool definitions, read
     *  and save the perception settings sheet JSON, read
     *  the flat perception config the Java service uses,
     *  ask whether a package is masked for perception, and
     *  summarize one snapshot string exactly as the model
     *  would receive it. All perception logic lives in
     *  Rust (pa-perception); the Java side only moves
     *  strings across this seam and answers the host calls
     *  through ToolHost. */
    public static native String nativePerceptionToolsJson();
    public static native String nativePerceptionSettingsJson();
    public static native boolean nativeSavePerceptionSettings(
        String json);
    public static native String nativePerceptionConfigJson();
    public static native boolean nativePerceptionMasked(
        String packageName);
    public static native String nativePerceptionSummarize(
        String snapshotJson);
    /** Actions and the second screen (Phase 8 part two, see
     *  HandsActivity, CapsuleActivity, and
     *  VirtualDisplayTools): read and save the actions
     *  settings sheet JSON, run the tap test against a named
     *  target, and step the virtual display session policy.
     *  The step call takes the persisted state word, one
     *  event word, and the platform facts JSON, and returns
     *  {"state","user_line","diag_line","input_allowed",
     *  "prompt_repair"}. All policy lives in Rust
     *  (pa-virtual-display and the actions crates); the Java
     *  side only moves strings across this seam and runs the
     *  platform work through ShizukuShim and
     *  VirtualDisplaySession. */
    public static native String nativeActionsToolsJson();
    public static native String nativeActionsSettingsJson();
    public static native boolean nativeSaveActionsSettings(
        String json);
    public static native String nativeActionsConfigJson();
    public static native String nativeActionsTestTap(String target);
    /** Hands emergency stop (Phase 8 part two): press the
     *  stop (the hardware key and the notification action
     *  call this), read whether the stop latch is set, and
     *  clear the latch when a hands run starts. The latch
     *  lives in Rust; the actions registry reads it before
     *  every call, so a pressed stop halts the hands at
     *  the next call. */
    public static native void nativeHandsStop();
    public static native boolean nativeHandsStopped();
    public static native void nativeHandsReset();
    public static native String nativeVirtualDisplayStep(
        String state, String event, String factsJson);
    /** Privilege bridge (0.36.60, see PrivilegeActivity
     *  and the Privilege* flow classes): step the start
     *  flow policy for Alpha83's own privileged server,
     *  read the flow config out of the named settings,
     *  and build the starter command for one road. All
     *  flow logic lives in Rust (pa-privilege-bridge);
     *  the Java side only moves strings across this
     *  seam. The pairing code never crosses this seam:
     *  it is not a fact and no method here takes it. */
    public static native String nativePrivilegeStep(
        String state, String event, String factsJson);
    public static native String nativePrivilegeConfigJson();
    public static native boolean nativeSetPrivilegeFixedPortEnabled(
        boolean enabled);
    public static native boolean nativeSetPrivilegeFixedPort(int port);
    public static native String nativePrivilegeStarterJson(
        String roadWord, String apkPath, String token);
    /** Memory (Phase 9, see MemoryActivity and MemoryKey):
     *  open and close the encrypted memory store with the
     *  key the shell holds in KeyVault, the memory screen
     *  seam (list, add, edit, forget preview and forget,
     *  clear), the encrypted export and import under a
     *  password the owner sets, the recall block for one
     *  plain chat turn, the checkpoint reads behind the
     *  resume dialog, and the two memory switch saves. All
     *  memory logic lives in Rust (pa-memory); the Java
     *  side only moves strings across this seam. Memory
     *  text crosses this seam only into the memory screen's
     *  own list read; it is never logged. */
    public static native boolean nativeMemoryOpen(String keyBase64);
    public static native void nativeMemoryClose();
    public static native String nativeMemoryListJson();
    public static native long nativeMemoryAdd(String text,
        String sourceChat);
    public static native String nativeMemoryAddChecked(String text,
        String sourceChat, String section, String agentId);
    public static native String nativeMemoryUpdateChecked(long id,
        String text, String previousText);
    /** Save one memory from a crew exchange, recording
     *  the speaking Pro's id (Phase 22 Step 4). */
    public static native long nativeMemoryAddCrew(String text,
        String sourceChat, String speakerProId);
    public static native boolean nativeMemoryUpdate(long id,
        String text);
    public static native String nativeMemoryForgetPreview(long id);
    public static native String nativeMemoryForget(long id);
    public static native long nativeMemoryClear();
    public static native String nativeMemoryExport(String path,
        String password);
    public static native String nativeMemoryImport(String path,
        String password);
    /** Memory organisation (NG24): set one memory's
     *  organisation from a JSON object with any of
     *  category, folder, pinned, enabled, keywords,
     *  trigger_only; fields left out keep their values.
     *  Answers {"ok":true} or {"ok":false,"error":...}
     *  with the store's own plain words. */
    public static native String nativeMemoryOrganise(long id,
        String orgJson);
    /** Memory organisation (NG24): folder actions from a
     *  JSON object: {"action":"list"} or
     *  {"action":"create","name":...} or
     *  {"action":"rename","name":...,"to":...} or
     *  {"action":"delete","name":...} or
     *  {"action":"move","ids":[...],"category":...,
     *  "folder":...}. Answers JSON with ok or the plain
     *  error. */
    public static native String nativeMemoryFolders(
        String actionJson);
    public static native String nativeMemoryRecallBlock(
        String threadId, String query, String brainClass);
    /** Memory sections (NG25): save one memory in a named
     *  section ("CHAT", "CODE", or "SHARED"), optionally as
     *  one Pro's private memory when agentId is non-empty.
     *  The new id, or -1 when the save was refused. */
    public static native long nativeMemoryAddSectioned(
        String text, String sourceChat, String section,
        String agentId);
    /** Memory sections (NG25): move one memory to a
     *  section and set or clear its owner (an empty agent
     *  id clears it back to the shared pool). */
    public static native boolean nativeMemorySetSection(long id,
        String section, String agentId);
    /** Memory sections (NG25): the recall block one scoped
     *  viewer (a section plus an optional Pro id) would
     *  receive, as JSON with the section word and label. */
    public static native String nativeMemoryRecallScopedJson(
        String section, String agentId, String query,
        String brainClass);
    /** Consolidation digests and the memory graph (NG26):
     *  the folder-hub graph view data as JSON, the
     *  consolidation surface (due flag, plans ready for
     *  review, live digests) as JSON, the reviewed
     *  approval that folds a plan's originals into its
     *  digest, and the restore that unfolds them. All
     *  logic lives in Rust (pa-memory); a stale review
     *  refuses in plain words and folds nothing. */
    public static native String nativeMemoryGraphJson();
    public static native String nativeMemoryConsolidationJson();
    public static native String nativeMemoryConsolidate(
        String idsCsv, String fingerprint, String text);
    public static native String nativeMemoryRestoreOriginals(
        long summaryId);
    /** Project-scoped memory (KG31): save under a project
     *  scope; a blank project saves to the shared pool. */
    public static native long nativeMemoryAddScoped(String text,
        String sourceChat, String project);
    /** The memory list JSON filtered to exactly one scope:
     *  a project name, or empty for the shared pool. */
    public static native String nativeMemoryListProjectJson(
        String project);
    /** Move one memory to a scope; blank means shared. */
    public static native boolean nativeMemorySetProject(long id,
        String project);
    /** Recall block for a turn in a project context: that
     *  project plus the shared pool, never another project. */
    public static native String nativeMemoryRecallBlockScoped(
        String threadId, String query, String brainClass,
        String project);
    public static native String nativeMemoryCheckpointJson(
        String threadId);
    public static native void nativeMemoryDiscardCheckpoint(
        String threadId);
    /** Set the personalization switch (off means chats load
     *  the off notice instead of saved memories) and persist
     *  the settings; true when the settings were written. */
    public static native boolean nativeMemorySetPersonalization(
        boolean on);
    /** Set the memory module switch (off means nothing is
     *  saved or loaded) and persist the settings; true when
     *  the settings were written. */
    public static native boolean nativeMemorySetEnabled(boolean on);
    /** Skills (Phase 10, see the Playbooks screen): open
     *  the skills store at the owner's playbook folder and
     *  pins file, set the skills module switch, read the
     *  catalog and one playbook's manifest as JSON, build
     *  the install approval ask for a waiting playbook and
     *  take the owner's answer, remove a playbook the owner
     *  added, import a playbook from its full text, and
     *  prepare the skills index and playbook block for one
     *  chat turn. All skills logic lives in Rust
     *  (pa-skills); the Java side only moves strings across
     *  this seam. Playbook body text crosses this seam only
     *  in the prepare answer; it is never logged. */
    public static native boolean nativeSkillsOpen(String userDir,
        String pinsPath);
    public static native boolean nativeSkillsSetEnabled(boolean on);
    public static native String nativeSkillsCatalogJson();
    public static native String nativeSkillsManifestJson(String name);
    public static native String nativeSkillsInstallAskJson(String name,
        int rung);
    public static native String nativeSkillsInstallAnswer(String name,
        String decision);
    public static native String nativeSkillsRemoveUser(String name);
    public static native String nativeSkillsImportUser(String text);
    public static native String nativeSkillsPrepareJson(
        String foregroundPackage, String query, String brainClass);
    public static native boolean nativeSkillsSetSkillEnabled(String name,
        boolean on);
    public static native int nativeSkillsSetSkillsEnabled(String namesJson,
        boolean on);
    public static native String nativeSkillsDocumentJson(String name);
    public static native String nativeSkillsSaveUser(String text);
    public static native String nativeSkillsValidateUser(String text);
    public static native String nativeSkillsSlashNames();
    public static native String nativeSkillsTemplate();

    // Standing jobs (Phase 21 step 3, core/29-standing-jobs
    // through app-core's jobs_jni): the jobs list state,
    // plain-words creation, the picker creation, pause,
    // resume, delete, the due launch, and the brief read.
    // Every answer is a small JSON object; a refusal
    // carries its plain words reason.
    public static native String nativeJobsStateJson(long nowMs,
        long utcOffsetSecs);
    public static native String nativeJobsParseWords(String words);
    public static native String nativeJobsCreateWords(String words,
        String playbookName, long nowMs);
    public static native String nativeJobsCreateForPlaybook(String name,
        String playbookName, String source, String kind,
        long minuteOfDay, String daysCsv, long nowMs);
    public static native String nativeJobsPause(String id, long nowMs);
    public static native String nativeJobsResume(String id, long nowMs);
    public static native String nativeJobsDelete(String id, long nowMs);
    public static native String nativeJobsLaunchNext(long nowMs,
        long utcOffsetSecs);
    public static native String nativeJobsRecordLink(String jobId,
        String threadId, String runId);
    public static native String nativeJobsRecordOutcome(String jobId,
        String outcome);
    public static native String nativeJobsBriefJson(long nowMs,
        long utcOffsetSecs);
    /* Skill attach (KG32, core/35-skill-attach): the chat
     * skill picker sheet's grouped rows for one search
     * query, the composer's slash list state for the text
     * at the cursor, the slash pick decision, and the
     * compose step that turns an attached skill plus the
     * typed note into the "/name note" text the existing
     * slash loader loads. These wires never load a skill
     * themselves; they are doors into the one loader. */
    public static native String nativeSkillAttachPickerJson(String query);
    public static native String nativeSkillAttachSlashJson(String text,
        int cursor);
    public static native String nativeSkillAttachPickJson(String name,
        String text, int start, int end);
    public static native String nativeSkillAttachCompose(String attached,
        String typed);
    public static native String nativeAutomationsStateJson(long nowMs,
        long utcOffsetSecs);
    public static native String nativeAutomationsSave(String id,
        String name, String stepsJson, String scheduleJson, long nowMs);
    public static native String nativeAutomationsPause(String id,
        long nowMs);
    public static native String nativeAutomationsResume(String id,
        long nowMs);
    public static native String nativeAutomationsDelete(String id,
        long nowMs);
    public static native String nativeAutomationsStartRun(String id,
        long nowMs);
    public static native String nativeAutomationsLaunchDue(long nowMs,
        long utcOffsetSecs);
    public static native String nativeAutomationsRecordStepLink(
        String runId, String threadId, String runRecordId);
    public static native String nativeAutomationsStepOutcome(String runId,
        String outcome, String detail, long nowMs);
    public static native String nativeCatalogConfigJson();
    public static native int nativeCatalogLoad(String cacheJson);
    public static native String nativeCatalogLookup(String providerKey,
        String modelId);
    public static native String nativeCatalogSearch(String query,
        int limit);
    public static native double nativeCatalogEstimate(String providerKey,
        String modelId, long inputTokens, long outputTokens);
}
