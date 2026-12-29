package parse

// OCR seam for image results.
//
// extractImage first reads the text an image embeds in its own
// metadata. When an OCR engine is available, this file then runs the
// engine over the image bytes and the recognized text joins the
// result: Metadata.OCRPending flips to false and the result records
// the engine name under the "ocr_engine" metadata property. When no
// engine is available, or the engine fails, or it recognizes no text,
// the image result stands exactly as it did before this seam existed:
// metadata only, OCRPending true, and a diagnostic event explaining
// which of the three happened. OCR never turns into a parse error:
// an upload must not fail because an optional engine is missing or
// having a bad day.
//
// Enablement is availability only, by design: if a "tesseract"
// binary is on PATH, OCR is on; if it is not, OCR is off. That keeps
// one binary honest in both worlds, the deployed image (whose
// Dockerfile installs tesseract-ocr) and a developer machine without
// it (where the extractor tests exercise the fallback). Two operator
// knobs exist as environment variables, following the CRITIC_ prefix
// convention of internal/config without this package depending on
// that one:
//
//	CRITIC_OCR=off            disables OCR even when tesseract exists
//	CRITIC_OCR_TIMEOUT_SEC=N  per image engine timeout, default 60s
//
// Engine access sits behind the ocrEngine interface. The production
// implementation shells out to the tesseract binary; tests drive the
// seam with a fake implementation through resolveOCREngine and never
// invoke a real binary.

import (
	"context"
	"fmt"
	"log/slog"
	"os"
	"os/exec"
	"path"
	"strconv"
	"strings"
	"time"
)

// DefaultOCRTimeout bounds one engine run when CRITIC_OCR_TIMEOUT_SEC
// is unset or unparsable. It is a default, not a constant callers are
// stuck with: the environment variable above moves it.
const DefaultOCRTimeout = 60 * time.Second

// ocrOutputCap bounds how much engine output one image may produce,
// so a pathological image cannot flood the extracted text store. The
// extracted text cap in Options still applies to the joined result.
const ocrOutputCap = 4 << 20 // 4 MiB

// tesseractBinary is the engine executable looked up on PATH.
const tesseractBinary = "tesseract"

// ocrEngine is the seam between image extraction and an OCR engine.
// Recognize returns the text recognized in the image bytes. The
// context carries the per image timeout; implementations must honor
// it. An empty string with a nil error means the engine ran and
// found no text, which is a fallback outcome, not a success.
type ocrEngine interface {
	Name() string
	Recognize(ctx context.Context, filename string, data []byte) (string, error)
}

// resolveOCREngine picks the engine for one image parse, or nil when
// OCR is unavailable. It is a variable so tests can substitute a fake
// engine (or nil) deterministically, whatever the host has installed.
var resolveOCREngine = defaultOCREngine

// defaultOCREngine returns the tesseract engine when the binary is
// on PATH and OCR has not been switched off, and nil otherwise.
func defaultOCREngine() ocrEngine {
	if ocrDisabled() {
		return nil
	}
	bin, err := exec.LookPath(tesseractBinary)
	if err != nil {
		return nil
	}
	return tesseractEngine{path: bin}
}

// ocrDisabled reports the CRITIC_OCR kill switch.
func ocrDisabled() bool {
	switch strings.ToLower(strings.TrimSpace(os.Getenv("CRITIC_OCR"))) {
	case "off", "0", "false", "no":
		return true
	}
	return false
}

// ocrTimeout resolves the per image engine timeout from the
// environment, falling back to DefaultOCRTimeout.
func ocrTimeout() time.Duration {
	raw := strings.TrimSpace(os.Getenv("CRITIC_OCR_TIMEOUT_SEC"))
	if raw == "" {
		return DefaultOCRTimeout
	}
	n, err := strconv.Atoi(raw)
	if err != nil || n <= 0 {
		return DefaultOCRTimeout
	}
	return time.Duration(n) * time.Second
}

// attemptOCR runs the resolved engine over one image and returns the
// recognized text and the engine name. Both come back empty when OCR
// is unavailable, fails, or recognizes nothing; the caller keeps the
// metadata only result in every one of those cases. Each outcome
// emits exactly one diagnostic event through opts, guarded for a nil
// Logger like every other emit in this package.
func attemptOCR(filename string, data []byte, opts Options) (string, string) {
	engine := resolveOCREngine()
	if engine == nil {
		opts.info("ocr_unavailable", "no OCR engine available; image result is metadata only",
			slog.String("file", filename))
		return "", ""
	}
	ctx, cancel := context.WithTimeout(context.Background(), ocrTimeout())
	defer cancel()
	text, err := engine.Recognize(ctx, filename, data)
	if err != nil {
		opts.warn("ocr_failed", "OCR engine failed; image result is metadata only",
			slog.String("file", filename), slog.String("engine", engine.Name()),
			slog.String("error", err.Error()))
		return "", ""
	}
	text = strings.TrimSpace(text)
	if text == "" {
		opts.info("ocr_empty", "OCR engine recognized no text; image result is metadata only",
			slog.String("file", filename), slog.String("engine", engine.Name()))
		return "", ""
	}
	opts.info("ocr_done", "OCR completed for image",
		slog.String("file", filename), slog.String("engine", engine.Name()),
		slog.Int("chars", len(text)))
	return text, engine.Name()
}

// warn emits one warning through the diagnostic seam, guarded for a
// nil Logger. parse.go defines refuse and info the same way; warn
// lives here because OCR fallback is the first caller that needs a
// degraded-but-successful event rather than a refusal.
func (o Options) warn(event, message string, args ...any) {
	if o.Logger == nil {
		return
	}
	o.Logger.Warn(module, event, message, args...)
}

// tesseractEngine is the production ocrEngine: it writes the image
// to a scratch file and runs the tesseract binary over it, reading
// the recognized text from stdout. The engine is stateless apart
// from the resolved binary path.
type tesseractEngine struct {
	path string
}

// Name names the engine for the result metadata: "tesseract".
func (e tesseractEngine) Name() string { return tesseractBinary }

// Recognize runs tesseract over data. The scratch file carries the
// image's real extension because tesseract sniffs some formats by
// extension rather than by content. The run dies with the caller's
// context, whose deadline attemptOCR sets from the configured
// timeout. Engine stderr is captured, bounded, and folded into the
// error so a failure says why without flooding the log.
func (e tesseractEngine) Recognize(ctx context.Context, filename string, data []byte) (string, error) {
	ext := strings.ToLower(path.Ext(filename))
	if ext == "" {
		ext = ".png"
	}
	tmp, err := os.CreateTemp("", "cw-parse-ocr-*"+ext)
	if err != nil {
		return "", fmt.Errorf("parse: ocr: create scratch file: %w", err)
	}
	defer os.Remove(tmp.Name())
	if _, err := tmp.Write(data); err != nil {
		tmp.Close()
		return "", fmt.Errorf("parse: ocr: write scratch file: %w", err)
	}
	if err := tmp.Close(); err != nil {
		return "", fmt.Errorf("parse: ocr: close scratch file: %w", err)
	}

	cmd := exec.CommandContext(ctx, e.path, tmp.Name(), "stdout")
	stdout := &ocrCappedBuffer{cap: ocrOutputCap}
	stderr := &ocrCappedBuffer{cap: 8 << 10}
	cmd.Stdout = stdout
	cmd.Stderr = stderr
	if err := cmd.Run(); err != nil {
		detail := strings.TrimSpace(stderr.String())
		if detail != "" {
			return "", fmt.Errorf("parse: ocr: %s failed: %w: %s", tesseractBinary, err, detail)
		}
		return "", fmt.Errorf("parse: ocr: %s failed: %w", tesseractBinary, err)
	}
	return stdout.String(), nil
}

// ocrCappedBuffer is an io.Writer that keeps at most cap bytes and
// silently discards the rest, so a runaway engine can neither flood
// memory nor block on a full pipe.
type ocrCappedBuffer struct {
	buf []byte
	cap int
}

func (w *ocrCappedBuffer) Write(p []byte) (int, error) {
	if room := w.cap - len(w.buf); room > 0 {
		keep := p
		if len(keep) > room {
			keep = keep[:room]
		}
		w.buf = append(w.buf, keep...)
	}
	return len(p), nil
}

func (w *ocrCappedBuffer) String() string { return string(w.buf) }
