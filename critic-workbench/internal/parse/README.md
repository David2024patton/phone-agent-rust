# internal/parse

Converts uploaded files into clean markdown text.

Text native formats are handled here with the standard library only:
.txt and .md pass through, .csv becomes a markdown table, .json is
pretty printed, and .html is stripped to text. Phase 2 formats are
handled by real extractors in this package, also standard library
only: .docx, .xlsx and .pptx are read as zip plus XML, .pdf text is
read by a pure Go extractor for uncompressed, FlateDecode and
ASCII85 plus FlateDecode content streams, and images (.png, .jpg,
.jpeg, .gif, .webp) yield their embedded text metadata plus OCR
text when an OCR engine is available (see ocr.go); the OCR pending
marker stays set on the result metadata whenever OCR did not run
or found nothing. A PDF whose text
layer this extractor cannot read (encrypted files,
unsupported filters, image only scans) is refused through the
ErrNeedsExtractor sentinel and the typed NeedsExtractorError, never
with invented text. Parse never panics and never returns a silent
empty success.

Module: parse

## Public surface

Types: `Metadata`, `NeedsExtractorError`, `Options`, `Result`.

Functions and methods: `Error`, `Is`, `Name`, `Parse`, `ParseWithOptions`, `Recognize`, `String`, `Write`.

Constants and variables: `DefaultMaxArchiveFileBytes`, `DefaultMaxArchiveFiles`, `DefaultMaxArchiveTotalBytes`, `DefaultMaxBytes`, `DefaultMaxExtractedBytes`, `DefaultMaxPDFPages`, `DefaultOCRTimeout`, `ErrCorrupt`, `ErrEmpty`, `ErrNeedsExtractor`, `ErrOversize`, `ErrUnsupported`, `FormatVersion`.

## Neighbors

Imports: `internal/diag`.
