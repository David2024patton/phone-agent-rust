# 03-downloader

Hugging Face search, quant picker, resumable downloads, GGUF header verification.

The resumable download engine is implemented: a Rust port of the
download logic from `DownloadService.java` and the download half of
`Updater.java`. It resumes from a `.part` file with HTTP Range
requests, follows redirects by hand (re-issuing the Range header on
every hop), restarts from zero when a server ignores Range, and
retries dropped connections. All limits, timeouts, buffer sizes,
and retry counts come from `core/01-config`; the HTTP transport is
ureq with automatic redirects off, behind a `Transport` trait so
tests run on a scripted fake with no network.

Public surface: `download` (model downloads, `Outcome::Done` or
`Outcome::Incomplete`), `download_update` (update APK downloads,
errors on a size mismatch), `download_once` (one connection), and
`fetch_text` (the version feed fetch).

Still to land: Hugging Face search, the quant picker, and GGUF
header verification.
