// Package verify is the proof engine for the workbench trust gate.
//
// Purpose: knowledge is only tagged proven_working when it was
// actually RUN and passed. This module produces the proof. Nothing
// here trusts a claim: it executes the script, captures what the
// process really printed and how it really exited, hashes the
// output, and stamps the time. If the run did not happen, or did
// not pass, the Proof says so in plain fields a caller can store
// beside the knowledge chunk it describes.
//
// Design rules:
//   - A failing script is a result, not a runner failure: a
//     non-zero exit comes back as a Proof with Passed=false and a
//     nil error. Only runner failures (missing file, unsupported
//     extension, timeout, spawn failure) return a non-nil error.
//   - Output is capped at 64 KiB so a runaway script cannot flood
//     the store. The hash covers exactly what was captured, so a
//     stored proof can always be recomputed from the same bytes.
//   - ExitCode is -1 whenever the process could not produce one,
//     for example a timeout kill, so -1 is never confused with a
//     real exit status.
//   - RunScript inherits the caller's environment, which is only
//     safe for material the operator already trusts. RunScriptEnv
//     replaces the environment wholesale with exactly the entries
//     the caller supplies, so a run over untrusted material can be
//     kept away from the server's own secrets (API keys, database
//     credentials) that live in the server process environment.
package verify

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"time"
)

// FormatVersion is the version stamped on every Proof record.
const FormatVersion = 1

// DefaultTimeout applies when RunScript gets a timeout <= 0.
const DefaultTimeout = 30 * time.Second

// MaxOutputBytes caps the combined stdout and stderr captured
// from a run. Output past the cap is truncated, never stored.
const MaxOutputBytes = 64 << 10

// Proof is the recorded evidence of one real execution. It is
// data, not an opinion: target, when it ran, how it exited, how
// long it took, and the SHA-256 of the output it produced.
type Proof struct {
	FormatVersion int       `json:"format_version"`
	Target        string    `json:"target"`
	RanAt         time.Time `json:"ran_at"`
	ExitCode      int       `json:"exit_code"`
	Passed        bool      `json:"passed"`
	OutputSHA256  string    `json:"output_sha256"`
	DurationMS    int64     `json:"duration_ms"`
}

// cappedWriter keeps at most MaxOutputBytes and silently accepts
// (and discards) the rest, so the child process never blocks on a
// full buffer and never sees a broken pipe from the cap.
type cappedWriter struct {
	buf []byte
}

func (w *cappedWriter) Write(p []byte) (int, error) {
	if room := MaxOutputBytes - len(w.buf); room > 0 {
		keep := p
		if len(keep) > room {
			keep = keep[:room]
		}
		w.buf = append(w.buf, keep...)
	}
	return len(p), nil
}

// runnerFor maps a file extension to the command that runs it.
// The bool is false for any unsupported extension.
func runnerFor(ext string) (string, bool) {
	switch ext {
	case ".sh", ".bash":
		return "sh", true
	case ".py":
		return "python3", true
	case ".go":
		return "go", true
	default:
		return "", false
	}
}

// RunScript executes the file at path with the runner chosen by
// its extension and returns the Proof of that execution.
//
// Runners: .sh and .bash via "sh", .py via "python3", .go via
// "go run". Any other extension returns a zero Proof and an error
// naming the extension as unsupported. A missing file is an error.
//
// The process runs with its working directory set to the file's
// directory, under a context that times out after timeout (or
// DefaultTimeout when timeout <= 0). Combined stdout and stderr
// are captured up to MaxOutputBytes.
//
// On timeout the returned Proof has Passed=false and ExitCode=-1,
// and the error is non-nil and explains the timeout. On any other
// non-zero exit the Proof carries the real exit code and the
// error is nil: the run happened, the script simply failed.
//
// The child inherits this process's environment. Callers running
// material they do not fully trust must use RunScriptEnv instead,
// so server secrets in the environment stay out of the child's
// reach (audit 2026-10-29, finding N1).
func RunScript(ctx context.Context, path string, timeout time.Duration) (Proof, error) {
	return runScript(ctx, path, timeout, nil, false)
}

// RunScriptEnv is RunScript with the child's environment replaced
// wholesale: the child sees exactly env, in "KEY=value" form, and
// nothing inherited from this process. An empty env runs the child
// with no environment variables at all. This is the variant the
// gate uses for staged, untrusted scripts: the caller passes a
// minimal environment (a plain PATH, a scratch HOME, a locale) and
// no server credential can leak into the run.
func RunScriptEnv(ctx context.Context, path string, timeout time.Duration, env []string) (Proof, error) {
	return runScript(ctx, path, timeout, env, true)
}

func runScript(ctx context.Context, path string, timeout time.Duration, env []string, scrubEnv bool) (Proof, error) {
	if timeout <= 0 {
		timeout = DefaultTimeout
	}
	ext := strings.ToLower(filepath.Ext(path))
	runner, ok := runnerFor(ext)
	if !ok {
		return Proof{}, fmt.Errorf("verify: unsupported extension %q for %s: only .sh, .bash, .py, and .go scripts can be run", ext, path)
	}
	info, err := os.Stat(path)
	if err != nil {
		return Proof{}, fmt.Errorf("verify: cannot stat %s: %w", path, err)
	}
	if info.IsDir() {
		return Proof{}, fmt.Errorf("verify: %s is a directory, not a script", path)
	}
	abs, err := filepath.Abs(path)
	if err != nil {
		return Proof{}, fmt.Errorf("verify: cannot resolve %s: %w", path, err)
	}

	args := []string{abs}
	if ext == ".go" {
		args = []string{"run", abs}
	}

	runCtx, cancel := context.WithTimeout(ctx, timeout)
	defer cancel()

	start := time.Now().UTC()
	out := &cappedWriter{}
	cmd := exec.CommandContext(runCtx, runner, args...)
	cmd.Dir = filepath.Dir(abs)
	if scrubEnv {
		// Replace, never merge: the child gets exactly the entries
		// the caller listed, so nothing from the server process
		// environment (keys, credentials) can reach it.
		cmd.Env = env
	}
	cmd.Stdout = out
	cmd.Stderr = out
	// Bound how long Wait can linger on a pipe held open by a
	// grandchild after the main process is killed.
	cmd.WaitDelay = time.Second

	runErr := cmd.Run()
	duration := time.Since(start)

	sum := sha256.Sum256(out.buf)
	proof := Proof{
		FormatVersion: FormatVersion,
		Target:        path,
		RanAt:         start,
		ExitCode:      -1,
		Passed:        false,
		OutputSHA256:  hex.EncodeToString(sum[:]),
		DurationMS:    duration.Milliseconds(),
	}

	// Timeout (or caller cancellation): the process was killed
	// before it could produce an exit code, so ExitCode stays -1
	// and the caller gets an error explaining what happened.
	if runCtx.Err() != nil {
		if errors.Is(runCtx.Err(), context.DeadlineExceeded) {
			return proof, fmt.Errorf("verify: timeout after %s running %s: process killed, no exit code", timeout, path)
		}
		return proof, fmt.Errorf("verify: run of %s interrupted: %w", path, runCtx.Err())
	}

	if runErr == nil {
		proof.ExitCode = 0
		proof.Passed = true
		return proof, nil
	}

	var exitErr *exec.ExitError
	if errors.As(runErr, &exitErr) {
		// A real exit status. A non-zero code is a result, not a
		// runner failure, so the error stays nil.
		proof.ExitCode = exitErr.ExitCode()
		proof.Passed = proof.ExitCode == 0
		return proof, nil
	}

	// The process could not even start (runner missing, exec
	// format error, and so on). ExitCode stays -1.
	return proof, fmt.Errorf("verify: could not run %s with %s: %w", path, runner, runErr)
}

// HashFile returns the hex SHA-256 of a file's bytes. It stamps
// exactly what was ingested, so a stored chunk can later be
// checked byte for byte against its source.
func HashFile(path string) (string, error) {
	f, err := os.Open(path)
	if err != nil {
		return "", fmt.Errorf("verify: cannot open %s: %w", path, err)
	}
	defer f.Close()
	h := sha256.New()
	if _, err := io.Copy(h, f); err != nil {
		return "", fmt.Errorf("verify: cannot hash %s: %w", path, err)
	}
	return hex.EncodeToString(h.Sum(nil)), nil
}
