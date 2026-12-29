package traindata

import (
	"bufio"
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"sync"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
)

// export.go is the sweep: read every critic-log JSONL file
// in the source directory, classify each line, and write
// the ready rows into one new dataset file in the dataset
// directory. A sweep is a full pass every time, so the
// dataset always reflects the source records as they stand;
// a missing source directory is an empty sweep, not an
// error, so the counts a caller reports stay honest on a
// store nobody has placed records in yet.

// Result is one sweep's facts: where the dataset landed and
// the row counts, the same facts the admin door returns.
type Result struct {
	DatasetPath      string `json:"dataset_path"`
	SourceFiles      int    `json:"source_files"`
	Written          int    `json:"written"`
	SkippedNotReady  int    `json:"skipped_not_ready"`
	SkippedMalformed int    `json:"skipped_malformed"`
}

// Observer receives a sweep's outcome counts for the
// metrics exporter (the train_dataset_rows_total counter,
// fed through cmd/workbench). Outcomes are "written",
// "not_ready", and "malformed".
type Observer interface {
	ObserveTrainExport(outcome string, count int)
}

var observerState struct {
	sync.RWMutex
	o Observer
}

// SetObserver installs the metrics observation seam. The
// boot wiring sets it; a nil observer (tests, unwired
// boots) simply records nothing.
func SetObserver(o Observer) {
	observerState.Lock()
	defer observerState.Unlock()
	observerState.o = o
}

func notifyObserver(res Result) {
	observerState.RLock()
	o := observerState.o
	observerState.RUnlock()
	if o == nil {
		return
	}
	o.ObserveTrainExport("written", res.Written)
	o.ObserveTrainExport("not_ready", res.SkippedNotReady)
	o.ObserveTrainExport("malformed", res.SkippedMalformed)
}

// Export runs one sweep over sourceDir and writes the
// dataset into datasetDir. The dataset file is written by
// temp file plus rename inside datasetDir, so a reader
// never sees a half-written dataset.
func Export(ctx context.Context, sourceDir, datasetDir string) (Result, error) {
	if strings.TrimSpace(datasetDir) == "" {
		return Result{}, fmt.Errorf("traindata: the dataset directory is not configured")
	}
	var rows []Row
	res := Result{}
	if strings.TrimSpace(sourceDir) != "" {
		entries, err := os.ReadDir(sourceDir)
		switch {
		case err == nil:
		case os.IsNotExist(err):
			entries = nil
		default:
			return Result{}, fmt.Errorf("traindata: read the critic-log source directory: %w", err)
		}
		names := make([]string, 0, len(entries))
		for _, e := range entries {
			if !e.IsDir() && strings.HasSuffix(e.Name(), ".jsonl") {
				names = append(names, e.Name())
			}
		}
		sort.Strings(names)
		res.SourceFiles = len(names)
		for _, name := range names {
			if err := sweepFile(filepath.Join(sourceDir, name), &res, &rows); err != nil {
				return Result{}, err
			}
		}
	}
	if err := ctx.Err(); err != nil {
		return Result{}, err
	}
	if err := os.MkdirAll(datasetDir, 0o755); err != nil {
		return Result{}, fmt.Errorf("traindata: create the dataset directory: %w", err)
	}
	name := "training-dataset-" + time.Now().UTC().Format("20060102T150405.000Z") + ".jsonl"
	finalPath := filepath.Join(datasetDir, name)
	tmp, err := os.CreateTemp(datasetDir, ".dataset-*")
	if err != nil {
		return Result{}, fmt.Errorf("traindata: create the dataset file: %w", err)
	}
	tmpName := tmp.Name()
	enc := json.NewEncoder(tmp)
	for _, row := range rows {
		if err := enc.Encode(row); err != nil {
			tmp.Close()
			os.Remove(tmpName)
			return Result{}, fmt.Errorf("traindata: write a dataset row: %w", err)
		}
	}
	if err := tmp.Close(); err != nil {
		os.Remove(tmpName)
		return Result{}, fmt.Errorf("traindata: close the dataset file: %w", err)
	}
	if err := os.Rename(tmpName, finalPath); err != nil {
		os.Remove(tmpName)
		return Result{}, fmt.Errorf("traindata: land the dataset file: %w", err)
	}
	res.DatasetPath = finalPath
	res.Written = len(rows)
	return res, nil
}

// sweepFile classifies one source file's lines into res and
// appends its ready rows. Blank lines are skipped uncounted.
func sweepFile(path string, res *Result, rows *[]Row) error {
	f, err := os.Open(path)
	if err != nil {
		return fmt.Errorf("traindata: open a critic-log source file: %w", err)
	}
	defer f.Close()
	sc := bufio.NewScanner(f)
	sc.Buffer(make([]byte, 0, 64<<10), 16<<20)
	for sc.Scan() {
		line := sc.Bytes()
		if len(strings.TrimSpace(string(line))) == 0 {
			continue
		}
		row, class := classify(line)
		switch class {
		case classReady:
			*rows = append(*rows, row)
		case classNotReady:
			res.SkippedNotReady++
		case classMalformed:
			res.SkippedMalformed++
		}
	}
	if err := sc.Err(); err != nil {
		return fmt.Errorf("traindata: read a critic-log source file: %w", err)
	}
	return nil
}

// NotifyRunClosed is the run-close trigger: the run path
// calls it when a panel run lands done. It no-ops when the
// module was never attached (tests, unwired boots) and when
// the export posture is off at either layer, the named
// opt-out. A posture that cannot be read is logged and does
// not sweep. The sweep itself runs in a goroutine: closing
// a run never waits on, and never fails on, an export.
func NotifyRunClosed() {
	sw, cfg, log, attached := attachedState()
	if !attached {
		return
	}
	ctx := context.Background()
	enabled, layer, err := sw.Posture(ctx, cfg.TrainExportEnabled)
	if err != nil {
		log.Error(Module, "train_export_posture_failed", "the train export posture could not be read at run close; no sweep ran", "error", err.Error())
		return
	}
	if !enabled {
		log.Info(Module, "train_export_opted_out", "train export is off; no sweep at run close", "layer", layer)
		return
	}
	go func() {
		res, err := Export(ctx, cfg.TrainSourceDir, cfg.TrainDatasetDir)
		if err != nil {
			log.Error(Module, "train_export_sweep_failed", "the run-close training dataset sweep failed", "error", err.Error())
			return
		}
		notifyObserver(res)
		log.Verdict(Module, "train_export_swept", "training dataset written at run close",
			"dataset_path", res.DatasetPath, "written", res.Written,
			"skipped_not_ready", res.SkippedNotReady, "skipped_malformed", res.SkippedMalformed,
			"source_files", res.SourceFiles)
	}()
}

// attachedState reads the package state the trigger needs.
func attachedState() (*Switch, config.Config, *diag.Logger, bool) {
	state.RLock()
	defer state.RUnlock()
	return state.sw, state.cfg, state.log, state.set
}
