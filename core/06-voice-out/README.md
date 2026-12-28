# 06-voice-out

Voice out: prepares reply text for the speech engine.

Phase 13 part one landed the text side of voice out:

- `speech_text`: `prepare_speech` runs the raw reply through `pa_inference::ThinkFilter` (fed whole, then flushed), so think content can never be spoken even when the source text was never filtered upstream; `stripped_think` records whether the filter saw a think block. The visible text is whitespace-normalized (runs collapse to single spaces, ends trimmed) and then chunked.
- `chunk`: sentence-aware splitting on `.`, `!`, `?`, and line breaks. The first chunk is capped at `first_chunk_chars`, cut at the last sentence or word boundary that fits, so the first sound comes fast (the Jarvis pattern). Later chunks are capped at `max_chunk_chars` and packed from whole sentences where they fit. A single over-long sentence is cut at word boundaries. No empty chunks; empty input gives an empty vec.

The caps are the named settings `voice_speech_first_chunk_chars` (60) and `voice_speech_max_chunk_chars` (240) in 01-config, passed in by the caller. The speech engine itself lives in the shell (Android text to speech), speaks only when `speech_out_enabled` is on, and takes its rate and voice from `voice_tts_rate` and `voice_tts_voice`.

Tests are in-crate: a scripted thinking reply speaks only the answer with `stripped_think` set, an unclosed think block speaks nothing, chunk sizes hold, the first chunk is shorter than the rest on a long reply, and sentences pack.
