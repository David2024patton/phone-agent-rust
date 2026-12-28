# DRIFT 0.36.89: Live Mode and the floating panel (KG29, U17)

## What shipped

- core/34-live-mode (pa-live-mode), one module folder
  with tiny one-job files: config (the Live settings
  values mirroring the original's LiveModeSettings,
  silence clamped to 600 to 3,000 ms), diag (Beacon
  event names, counts only, never speech or reply
  text), prompt (the system prompt per access level
  and the start_task schema, brief extraction, and
  tool gate), transcript (the one-message saved form
  and its parser), session (the phase machine),
  voice_route (the U17 contract), and panel (the
  panel state and the assistant availability check).
- Live Mode's shape matches the original's: a
  hands-free voice conversation beside the chat for
  planning, on a lighter model when one is saved.
  Access levels Talk, Read (default), and Start
  tasks change only the reach, exactly as the
  original's LiveModeAccess does. start_task fires
  only at its level and only on an explicit
  go-ahead, with a complete brief; below its level
  the refusal wording is the original's.
- The session machine carries the original's rules:
  phases starting, listening, thinking, speaking,
  paused; the microphone reopens after every reply;
  the orb tap interrupts or pauses; consecutive
  utterances join so roles keep alternating; a
  failed turn rolls the conversation back and parks
  paused with the plain reason; a stopped turn keeps
  the partial reply in the transcript.
- The transcript saves as ONE user message in the
  chat, id "live-" plus the session id, in the
  original's exact saved form (the fixed note, User
  and Assistant paragraphs, one paragraph per side),
  capped at 60,000 characters. Parse reverses format
  in the crate tests, and the chat transcript rides
  the first spoken message under chat_transcript
  tags, as the original's requestMessages does.
- U17 is settled as a contract, not an accident:
  voice_route's route_for_turn returns the saved
  TTS engine and the saved or default voice for
  every turn, proven identical across turns 0 to 7
  in the crate tests and on the native wire. The
  listener's transcription road follows the saved
  voice engine: cloud whisper unless the engine is
  the inbuilt one, the original's LiveListener
  switch.
- The floating panel is a VoiceInteractionSession
  window shown over the current app while Alpha83
  is the chosen digital assistant. It is NOT a
  draw-over-other-apps overlay: no
  SYSTEM_ALERT_WINDOW permission is requested
  anywhere in the app, matching the original.
  AssistantPanelService, AssistantPanelSessionService,
  AssistantPanelSession (drag line, state line, text
  field, Send, Talk, Close), and
  AssistantRecognitionService are declared with
  res/xml/alpha_assistant.xml. The recognition
  service declines every request, like the
  original's, because the panel is text first.
- The availability check is the original's
  AssistantCheck: facts (active, voice recognizers
  feature, role available, main profile, low RAM,
  device identity) map to active, unsupported,
  other profile, pick on Samsung, or pick, with the
  plain-English report. It runs on the Live surface
  against the real device facts the shell reads.
- Java: LiveActivity (Live and panel settings,
  access cycle, silence field, Start, Listen once
  through the platform recognizer, Send as
  utterance, orb tap, Send plan, End with the
  transcript view, the panel report), Core natives,
  and the two Settings rows (Live Mode, Assistant
  over other apps) now open the real surface
  instead of their slots.
- Telemetry: the shell pulses the pa-live-mode diag
  event names (live_mode.started, live_mode.turn,
  live_mode.spoken, live_mode.task_handed,
  live_mode.refused, live_mode.ended,
  live_panel.shown, live_panel.sent) at the moments
  those things happen. Names and counts only; no
  speech, reply, or transcript content ever rides a
  pulse or a diag line.

## Finisher seam fix (landing prep, on the rebased tree)

- The hand seam trace at landing prep found two
  places where a surface could move while its
  switch was off, and both are now gated. The
  floating panel session reads its named switch
  (assistant_panel_enabled, off by default) on the
  settings wire: while the switch is off it builds
  no content, takes no panel state step, emits no
  pulse, and finishes the moment it is shown; any
  read failure reads as off. And on the Live
  surface, Listen once and Send as utterance now
  run only after the native session machine has
  accepted a start, which it refuses while
  live_mode_enabled is off, so the recognizer never
  starts with the master switch off.

## Deliberate differences

- Transcription rides our landed voice-in roads
  (core/05-voice-in capture and the platform
  recognizer on the surface), not a Groq-only Live
  road. The engine choice still follows the saved
  voice settings, which is the original's switch
  shape; there is no second voice stack.
- The panel session window uses plain Android
  views, not Compose; ours has no Compose anywhere.
- The product name in the prompt and the panel is
  Alpha83; the original's prompt names its own
  product. The wording is otherwise the original's.

## Honest gaps

- The in-surface streaming reply is not wired in
  this release. Utterances, the phase machine,
  spoken replies through TtsSpeaker, and the
  transcript all run on the Live surface, and Send
  plan hands the conversation to the chat exactly
  like the original's sendPlan; but the live
  model's streaming answer inside the surface
  rides the chat's provider door from the chat
  screen, not from LiveActivity. The session step
  wire carries reply and failure for the surface's
  driver, and the crate machine is fully tested;
  the missing piece is the provider call inside
  the surface.
- The panel's Send opens the app with the line
  riding an intent extra (live_panel_text); the
  chat does not yet read that extra into a draft.
  The panel decision itself (empty draft sends
  nothing, spoken flag, screen flag, per-showing
  count) is native and tested.
- The screen as context: the panel session
  receives the system's assist data in onShow, but
  reading it into a run is the perception door's
  work and is not wired here.
- The original pauses Live when the app leaves the
  foreground; our surface steps pause on the orb
  and on End, and the recognizer stops with the
  activity, but there is no lifecycle hook stepping
  the native machine to paused on backgrounding.

## PHONE-PROOF (exact end-test steps)

The emulator cannot grant or prove these; they
settle only on David's phone:

1. Microphone and a real Live conversation: open
   Settings, Live Mode; turn Live Mode on, leave
   Access at Read only and Speak replies on, Save.
   Tap Start Live (phase shows Listening), tap
   Listen once, grant the microphone when Android
   asks, say a planning question, tap Send as
   utterance if the recognizer did not send it,
   and confirm the phase cycles Thinking, Speaking,
   Listening and the reply is spoken in the saved
   voice. End and confirm the transcript text shows
   the exchange in the saved form.
2. The assistant role and the floating panel: in
   system Settings, Apps, Default apps, Digital
   assistant app, pick Alpha83. Go to another app,
   invoke the assistant (long press home or the
   corner swipe), and confirm the panel appears
   over that app with its drag line, state line,
   text field, and Send, Talk, and Close buttons.
   Type a line, tap Send, and confirm the app
   opens. Back on the Live surface, tap Check
   assistant panel and confirm the verdict reads
   active.
3. The declining recognizer: with Alpha83 as the
   assistant, confirm the app's own dictation in a
   chat still transcribes (it must not route to
   this app's declining recognition service).
4. Silence timing: set the quiet time to 600 and
   then to 3000 on the Live surface, Save each
   time, and confirm Listen once waits about that
   long after speech before sending the utterance.

## Gates and build

- Gate counts and build receipts are in the PR
  receipts comment for this release.
