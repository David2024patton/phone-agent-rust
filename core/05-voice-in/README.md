# 05-voice-in

Voice in: voice activity detection, segmentation, WAV encoding, and transcription through David's own whisper.cpp server door.

Phase 13 part one landed the server road:

- `vad`: frame energy VAD on a fixed internal 20 ms frame. RMS over i16 samples; a frame is speech when its RMS is at or above the threshold.
- `segmenter`: turns pushed PCM into speech segments. A segment opens after `min_speech_ms` of speech with a 200 ms pre-roll in front, closes after `silence_ms` of silence (closing silence trimmed) or at `max_segment_ms` as a forced cut (speech may reopen at once after a cut), and a trailing open segment comes out of `finish()`. Every push reports a smoothed level (fast attack, slow release, RMS over the full-scale RMS), whether speech is active, and cumulative speech and total milliseconds. All knobs come from `VadConfig::from_settings`.
- `wav`: canonical 44-byte header, mono 16-bit PCM WAV encoding.
- `transcribe`: the whisper.cpp door client on ureq 2. `GET {base}/health` for the health check; `POST {base}/inference` with a hand-built multipart body (WAV in the `file` field, `response_format=verbose_json`), optional Basic auth (hand-rolled base64, no extra dependency). Failures are `DoorError` values whose Display speaks in plain words: the door could not be reached, the door refused with its status, the door's reply could not be read.
- `road`: the transcription road choice. `server` is built; `on_device` is the offline Whisper road, Phase 13 part two, not built in this release. Unknown setting values fall back to the server road and report themselves unrecognized. `active_url` picks the public twin or the tailnet door by `transcription_use_public`.
- `gate`: the device gate that runs before voice work. It refuses in plain words when voice is off, when the on-device road is chosen (the honest part-two reason, gated on the feed decision), or when free memory is under the floor, naming both numbers.

Every value the module runs on is a named setting in 01-config (the `voice_*` and `transcription_*` fields). Tests are in-crate and use no network: synthetic PCM through the VAD and segmenter, WAV header bytes, road parsing, gate verdicts, transcript JSON fixtures, and the multipart body shape.
