// Command corpuscheck proves the production ingest code path can
// mechanically process real files end to end: parse, then flatten,
// with the production default caps from internal/config. It is a
// readiness probe for the gated ingest pipeline, not a panel runner:
// it makes no MiMo call, so a clean run means the corpus is ready
// for a keyed panel run, not that the panel passed it.
//
// For each file argument it prints the byte size, the extracted
// character count, the block count flatten produced, per-stage
// durations, and any refusal with its exact error kind. It also
// probes flatten with its package default cap, because that default
// (1 MiB) is what a caller gets when it passes no cap, and the
// project corpus does not fit under it: the probe makes that cap
// behaviour visible instead of assumed.
//
// The path mirrors production exactly. Uploads staging calls
// parse.Parse(name, data, maxParseBytes), which is ParseWithOptions
// with only MaxBytes set, so every other parse cap sits at the parse
// package default here too. Staging then calls
// flatten.FlattenText(name, text, len(text)). The runs path flattens
// with MaxUploadBytes instead; both corpus extractions are smaller
// than that cap, which the report out of this command states.
//
// Memory discipline: the raw bytes are released as soon as parse
// returns, and the extracted text is released as soon as flatten
// returns, so this command never holds a stage it has finished with.
// What it cannot avoid is inside the APIs themselves: parse returns
// the whole extracted text as one string while the input bytes are
// still live, and flatten copies block text out of that string while
// the string is still live. The per-file peak RSS printed at the end
// is measured from /proc/self/status VmHWM where available.
//
// Exit status is 0 only when every file cleared the production
// parse and flatten path. Refusals are reported, never hidden.
//
// Module: corpuscheck
package main

import (
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"runtime"
	"strings"
	"time"
	"unicode/utf8"

	"criticworkbench/internal/config"
	"criticworkbench/internal/flatten"
	"criticworkbench/internal/parse"
)

// fileResult is the measured outcome for one input file. A stage
// that refused is named in RefusedStage and its error kind and text
// are carried verbatim; later stages are then skipped.
type fileResult struct {
	Path     string
	Base     string
	Size     int64
	ReadDur  time.Duration
	ParseDur time.Duration
	FlatDur  time.Duration

	TextBytes   int
	TextChars   int
	PageCount   int
	Blocks      int
	BlockBytes  int
	BlockMin    int
	BlockMax    int
	FlatOK      bool
	ProbeKind   string // flatten outcome under the flatten package default cap
	ProbeDetail string

	RefusedStage string
	ErrKind      string
	ErrText      string

	PeakRSSBytes int64 // VmHWM after this file, -1 when unavailable
}

// errorKind classifies an error from the parse or flatten packages
// into the exact refusal kind the report prints. The kind strings
// match the parse package diagnostic refusal events.
func errorKind(stage string, err error) string {
	switch {
	case errors.Is(err, parse.ErrOversize):
		return "oversize"
	case errors.Is(err, parse.ErrEmpty):
		return "empty"
	case errors.Is(err, parse.ErrNeedsExtractor):
		return "needs_extractor"
	case errors.Is(err, parse.ErrCorrupt):
		return "corrupt"
	case errors.Is(err, parse.ErrUnsupported):
		return "unsupported"
	case errors.Is(err, flatten.ErrOversize):
		return "oversize"
	default:
		return stage + "_failed"
	}
}

// checkFile runs one file through the production parse and flatten
// path under cfg's caps and measures every stage.
func checkFile(path string, cfg config.Config) fileResult {
	r := fileResult{Path: path, Base: filepath.Base(path), PeakRSSBytes: -1}

	start := time.Now()
	data, err := os.ReadFile(path)
	r.ReadDur = time.Since(start)
	if err != nil {
		r.RefusedStage = "read"
		r.ErrKind = "read_failed"
		r.ErrText = err.Error()
		return r
	}
	r.Size = int64(len(data))

	maxParse := int(cfg.MaxParseBytes)
	if cfg.MaxParseBytes > int64(^uint(0)>>1) {
		maxParse = int(^uint(0) >> 1)
	}

	start = time.Now()
	res, perr := parse.ParseWithOptions(r.Base, data, parse.Options{MaxBytes: maxParse})
	r.ParseDur = time.Since(start)
	// The raw bytes are dead from here on; drop the reference before
	// flatten allocates its blocks so the two never pile up.
	data = nil
	if perr != nil {
		r.RefusedStage = "parse"
		r.ErrKind = errorKind("parse", perr)
		r.ErrText = perr.Error()
		r.PeakRSSBytes = peakRSS()
		return r
	}
	text := res.Text
	r.TextBytes = len(text)
	r.TextChars = utf8.RuneCountInString(text)
	r.PageCount = res.Metadata.PageCount

	start = time.Now()
	blocks, ferr := flatten.FlattenText(r.Base, text, len(text))
	r.FlatDur = time.Since(start)
	if ferr != nil {
		r.RefusedStage = "flatten"
		r.ErrKind = errorKind("flatten", ferr)
		r.ErrText = ferr.Error()
		r.PeakRSSBytes = peakRSS()
		return r
	}
	r.FlatOK = true
	r.Blocks = len(blocks)
	for i, b := range blocks {
		n := len(b.Text)
		r.BlockBytes += n
		if i == 0 || n < r.BlockMin {
			r.BlockMin = n
		}
		if n > r.BlockMax {
			r.BlockMax = n
		}
	}
	blocks = nil

	// Default-cap probe: a non-positive cap selects the flatten
	// package default of 1 MiB, which is the behaviour a careless
	// future caller would get. It refuses on the input size check
	// before splitting, so this probe is cheap even on 48 MB of
	// extracted text.
	if _, err := flatten.FlattenText(r.Base, text, 0); err != nil {
		r.ProbeKind = errorKind("flatten", err)
		r.ProbeDetail = err.Error()
	} else {
		r.ProbeKind = "accepted"
	}
	text = ""

	r.PeakRSSBytes = peakRSS()
	return r
}

// peakRSS returns the process peak resident set size in bytes from
// /proc/self/status (VmHWM), or -1 when it cannot be read.
func peakRSS() int64 {
	raw, err := os.ReadFile("/proc/self/status")
	if err != nil {
		return -1
	}
	for _, line := range strings.Split(string(raw), "\n") {
		if !strings.HasPrefix(line, "VmHWM:") {
			continue
		}
		var kib int64
		if _, err := fmt.Sscanf(strings.TrimPrefix(line, "VmHWM:"), "%d", &kib); err != nil {
			return -1
		}
		return kib << 10
	}
	return -1
}

func mib(n int64) string {
	return fmt.Sprintf("%.1f MiB", float64(n)/(1<<20))
}

// printResult renders one file's measured outcome.
func printResult(r fileResult) {
	fmt.Printf("== %s\n", r.Base)
	fmt.Printf("   path:            %s\n", r.Path)
	fmt.Printf("   size_bytes:      %d (%s)\n", r.Size, mib(r.Size))
	fmt.Printf("   read_duration:   %s\n", r.ReadDur.Round(time.Microsecond))
	if r.RefusedStage != "" {
		fmt.Printf("   REFUSED stage=%s kind=%s\n", r.RefusedStage, r.ErrKind)
		fmt.Printf("   error:           %s\n", r.ErrText)
		return
	}
	fmt.Printf("   parse_duration:  %s\n", r.ParseDur.Round(time.Microsecond))
	fmt.Printf("   pages:           %d\n", r.PageCount)
	fmt.Printf("   text_bytes:      %d\n", r.TextBytes)
	fmt.Printf("   text_chars:      %d\n", r.TextChars)
	fmt.Printf("   flatten_cap:     len(text) = %d bytes (staging call)\n", r.TextBytes)
	fmt.Printf("   flatten_dur:     %s\n", r.FlatDur.Round(time.Microsecond))
	fmt.Printf("   blocks:          %d\n", r.Blocks)
	fmt.Printf("   block_bytes_sum: %d (lossless when equal to text_bytes)\n", r.BlockBytes)
	if r.Blocks > 0 {
		fmt.Printf("   block_min_bytes: %d\n", r.BlockMin)
		fmt.Printf("   block_max_bytes: %d\n", r.BlockMax)
		fmt.Printf("   block_mean_chars: %.0f (estimate basis)\n", float64(r.TextChars)/float64(r.Blocks))
		sections := (r.TextChars + 99999) / 100000
		fmt.Printf("   sections_at_100k_chars: %d (ESTIMATE)\n", sections)
	}
	fmt.Printf("   flatten_default_cap_probe: %s", r.ProbeKind)
	if r.ProbeDetail != "" {
		fmt.Printf(" (%s)", r.ProbeDetail)
	}
	fmt.Printf("\n")
	if r.PeakRSSBytes >= 0 {
		fmt.Printf("   peak_rss_after:  %s\n", mib(r.PeakRSSBytes))
	}
}

func run(paths []string) int {
	cfg := config.Defaults()
	fmt.Println("corpuscheck: production parse and flatten path, default caps")
	fmt.Printf("caps: MaxParseBytes=%d (%s), MaxUploadBytes=%d, parse extracted cap=%d, flatten default cap=%d\n",
		cfg.MaxParseBytes, mib(cfg.MaxParseBytes), cfg.MaxUploadBytes,
		parse.DefaultMaxExtractedBytes, flatten.DefaultMaxBlockBytes)
	failures := 0
	for _, p := range paths {
		r := checkFile(p, cfg)
		printResult(r)
		if r.RefusedStage != "" {
			failures++
		}
		runtime.GC()
	}
	if failures > 0 {
		fmt.Printf("corpuscheck: %d of %d files refused on the production path\n", failures, len(paths))
		return 1
	}
	fmt.Printf("corpuscheck: all %d files cleared parse and flatten\n", len(paths))
	return 0
}

func main() {
	if len(os.Args) < 2 {
		fmt.Fprintln(os.Stderr, "usage: corpuscheck <file> [file...]")
		os.Exit(2)
	}
	os.Exit(run(os.Args[1:]))
}
