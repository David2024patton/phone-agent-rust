# DRIFT 0.25.0: Phase 13 part one (voice), as shipped

Version 0.25.0, versionCode 33, built from the tree after
0.24.0 (5f71df3). This file records what the phase actually
landed, where it differs from the plan's letter, and every
gap known at ship time.

## The split, and why

Phase 13 as written builds on-device transcription with
whisper-rs (step 2). That road adds a native library, and
the APK had 416,324 bytes of headroom under the update
feed's 100 MiB (104,857,600 byte) file limit. The library
does not fit. So this release is Phase 13 part one:
everything in the phase that needs no new native library.
The on-device Whisper road is Phase 13 part two, gated on
David's feed-host decision (his own server versus Git
LFS), which was still open at ship time. Part two's Gate
values are recorded in STATUS.md now, before its builder
runs: the eight-phrase set and the 10 percent word-error
ceiling (the named setting voice_wer_ceiling_percent),
measured on David's TCL with the model part two chooses.
The finished 0.25.0 APK is 104,564,156 bytes, 293,444
bytes (about 0.28 MiB) under the limit. Any further
growth of any size needs the feed decision first.

## What shipped

- core/05-voice-in is a real crate, one file per job:
  vad.rs (20 ms frames, RMS against the named energy
  threshold), segmenter.rs (200 ms pre-roll, a segment
  closes after the named silence gap with the closing
  silence trimmed, a forced cut at the named maximum with
  an immediate reopen on continuing speech, and a live
  level with fast attack and slow release), wav.rs (the
  canonical 44-byte header), base64.rs, transcribe.rs
  (the door client: GET /health, POST /inference with a
  hand-built multipart body, the file field named "file",
  response_format=verbose_json, a 30 second timeout, an
  optional Basic sign-in), road.rs, gate.rs (the device
  gate and memory-fit check in plain words), lib.rs.
- core/06-voice-out is a real crate: speech_text.rs and
  chunk.rs. prepare_speech runs the reply through a fresh
  ThinkFilter fed whole and flushed, so think content is
  removed before any speech text exists, normalizes
  whitespace, and chunks sentence-aware: the first chunk
  capped separately (voice_speech_first_chunk_chars, 60)
  so first sound comes fast, later chunks packed from
  whole sentences up to voice_speech_max_chunk_chars
  (240), over-long sentences cut at word boundaries.
- Transcription, server road: the settings are
  transcription_road ("server" or "on_device", default
  "server"), transcription_server_url
  (http://100.69.46.95:19417, David's own Whisper door
  from the Omi build), transcription_public_url
  (https://omi.itak.live), and transcription_use_public.
  The on_device value exists and the gate refuses it in
  plain words until part two. The public door is wired
  but key-gated: its sign-in ("user:pass") is entered on
  the Voice screen and kept only in the KeyVault under
  the record voice_door_auth, never logged; a 401 from
  that door says the door needs its key.
- The shell: MicCapture (AudioRecord, 16-bit PCM mono at
  the configured rate, about 100 ms chunks, the device
  gate before anything records), VoiceSessionService (a
  foreground service with the microphone type, a bounded
  partial wake lock, its own notification channel),
  VoiceController (the dictation flow on both composers:
  permission with resume on grant, the gate with the
  phone's real free RAM, per-segment transcription in
  order on one worker while recording continues, the
  settle writes base text plus transcript and honors the
  Auto send switch), TtsSpeaker (Android TextToSpeech;
  the offline gate settles before anything is offered: a
  missing engine, no voice, or a voice that needs the
  network all read as unavailable with the reason in
  plain words; a configured network voice is refused),
  VoiceActivity (the Voice & speech screen), VoiceConfig
  and ScreenGate. The manifest gains RECORD_AUDIO and
  FOREGROUND_SERVICE_MICROPHONE.
- The cascade: dictation is tap-to-start, tap-to-stop
  (the plan's push-to-talk first). The transcript lands
  in the input per completed segment and stays as the
  chat record. Replies carry a speak control; the
  speak-replies switch speaks chat replies and agent-run
  finishes on its own. Two Gate rules land: a voice
  session runs under the foreground service and wake
  lock so a short exchange survives the screen going
  off, and a world-acting approval ask with the screen
  off is held before the prompt is shown (ApprovalPrompt
  starts its expiry timer only at show time, verified in
  code, so a held ask cannot expire unseen) with the
  diagnostics line "approval ask held: screen is off,
  spoken approval is not approval".
- The emblem: HeroEmblemView.feedVoiceLevel carries the
  mic level while listening and the speech level (from
  the speech engine's word-range callbacks) while the
  app talks, into the view's reserved level input. Above
  the 0.03 floor the ring step and seam scan cadences
  scale with the level (capped at 6x, with minimums) and
  a peak crossing 0.85 fires one plate lock pulse;
  below the floor the GenerationState cadence stands.
  Mechanical motion only. The emblem lives on the
  workspace home surface, not the chat screen, as
  before.
- Settings, all in 01-config with doc comments and
  defaults tests: voice_enabled (true),
  transcription_road, transcription_server_url,
  transcription_public_url, transcription_use_public
  (false), voice_sample_rate_hz (16000),
  voice_max_record_seconds (180), the five VAD values,
  voice_memory_fit_min_free_mb (256),
  voice_wer_ceiling_percent (10),
  voice_speech_first_chunk_chars (60),
  voice_speech_max_chunk_chars (240), voice_tts_rate
  (1.0), voice_tts_voice (""), and speech_out_enabled
  (false) wired as the speak-replies switch.

## Two bugs the emulator drive caught, both fixed in this release

The host gates were green (980 workspace tests) before
the first emulator drive. The drive found two real bugs
that no host test could reach, because both live in the
JNI session path the unit tests cannot call:

1. A self-deadlock on every dictation start. The voice
   JNI start, stop, and capped-push paths called
   state::diag_log from inside a state::with_state
   closure; diag_log takes the same state lock, which is
   a plain non-reentrant Mutex, so the calling thread
   waited on its own lock forever. On the emulator the
   first mic tap froze the app (ANR trace: main thread in
   nativeVoiceSessionStartJson, every other thread idle
   in futex wait). Fix: diag lines are collected inside
   the closure and emitted after with_state returns
   (write_segment and finish_session hand their messages
   back instead of logging), with the reason written at
   the site. The config setters already used this shape
   and were not affected.
2. The session service wiped the session it served.
   VoiceSessionService calls Core.setup on start, like
   the download service; setup's refresh path replaced
   the whole AppState and voice_session went with it, so
   the first capture push after every start answered "no
   voice session is recording". Fix: init_full's refresh
   now carries the live voice session over, next to the
   last_thought it already kept, and the doc comment
   names why. After both fixes the full lifecycle ran
   clean on the emulator: session started, capture at
   16000 Hz, pushes flowing, stop settled, service
   stopped, no refusals (diag log, 2026-12-21 10:15).

## Proof, and how each piece was driven

- Host gates: 980 workspace tests green (925 at 0.24.0;
  the new crates carry 36 pa-voice-in and 15 pa-voice-out
  tests, pa-android-core is at 39 including the voice
  config seam, and pa-config's defaults and round-trip
  tests cover every voice setting), clippy -D warnings
  clean, fmt clean, readelf sweep clean (the same six
  libraries as 0.24.0; every NEEDED a sibling or Android
  system lib; no new native library), no-secret grep
  clean over tree and APK, all 16 voice JNI exports
  present in the shipped libphoneagent.so.
- The door, live: from ubuntu-server, POST /inference
  with the exact multipart shape the crate builds,
  carrying the door's own JFK test clip, returned the
  transcript word-perfect with its segments array
  (2026-12-21). The request shape matches the door's own
  test-transcribe.sh field for field on the fields that
  matter (file, response_format=verbose_json).
- The shipped app, on the emulator (captures 151 to 158
  in app-captures/captures/): the home composer with the
  real mic button; dictation recording (mic glyph in the
  accent color, capture at 16000 Hz in diagnostics); the
  settled home after stop; the Voice & speech screen
  (server road chosen, the active door address named,
  the privacy statement card in the plan's words); the
  door check popup ("The door at
  http://100.69.46.95:19417 answered and is ready. It
  says: {"status":"ok"}") served by the app's own health
  call from inside the guest; the speech card (the TTS
  availability line reads "ready, en-US-language (works
  without the internet)", so the offline gate passed the
  emulator's voice) with "Hear a sample" driven:
  diagnostics show "tts: speaking 2 chunks" through the
  voice service; the on-device road state with its
  part-two note; the public door on, with its sign-in row
  reading "(not saved)".
- The think-stripper proof is the scripted one the plan
  names, at the seam it can be proven: pa-voice-out's
  tests feed a reply carrying a think block through
  prepare_speech and check the spoken text and chunks
  hold none of it, and the JNI speak path runs that same
  function for every spoken reply.

## Gaps, named honestly

- No speech reached the segmenter on the emulator, so
  no live partial transcript was captured. The emulator
  runs on ubuntu-server, which has no PulseAudio server
  and no passwordless sudo to install one; this emulator
  build's only working host audio backend is PulseAudio
  ("Could not init `pa' audio driver" in its log; the
  alsa and sdl driver names are unknown to it, checked
  live). An ALSA file-plugin feed of the JFK clip was
  built and ready and never reached the guest for that
  reason. Capture itself is proven (AudioRecord running,
  chunks flowing, the VAD correctly reporting no speech
  in silence), the door is proven live, and the chain
  between them is proven by the crate tests. The first
  real dictated words are David's on-phone proof.
- Step 6 is David's, as the plan writes it: dictate a
  three-sentence job on the TCL, hear the answer, check
  the transcript. Not claimed here.
- The public transcription door is wired but unproven:
  it needs its sign-in typed on the phone (the key lives
  on the server, never in chat), and until then its
  transcription calls answer 401 and the app says the
  door needs its key.
- Speech was exercised through the emulator's dead audio
  backend, so utterances were queued and ranged (the
  diagnostics and callbacks prove the pipeline) but
  nothing was heard. The first heard sample is David's.
- The screen-off approval hold is code-verified (the
  prompt's timer starts at show time; the hold sits in
  the one ask seam) but was not driven live: the
  emulator's free model does not call tools, the same
  standing gap as Phases 8 and 10.
- The HomeSurface permission seam is wired end to end
  (HomeActivity forwards its result), but a microphone
  grant made from the home surface was not driven live;
  the chat composer's grant-and-resume was the designed
  path and the home controller re-checks the permission
  at tap time regardless.
- The omni model's own speech-out (lfm3a-gen) stays a
  named remainder from 0.20.0: no driver exists at the
  pinned llama.cpp. Spoken replies here are Android's
  speech engine, which the plan's step 3 allows first.
