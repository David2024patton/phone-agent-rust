package packbuild

// The exec seam: every external tool the builder runs (git,
// Repomix, the Python skill scripts, the toolchain probes)
// goes through CommandRunner, so tests drive the whole build
// with fakes that emit canned tool output over a fixture
// repo, and the real runner stays a thin os/exec shell.

import (
	"bytes"
	"context"
	"errors"
	"fmt"
	"os/exec"
	"strings"
)

// CommandResult is one finished command: what it printed and
// how it exited. A non-zero exit is a result, not an error;
// Run returns an error only when the command could not start
// or the context ended it.
type CommandResult struct {
	Stdout   []byte
	Stderr   []byte
	ExitCode int
}

// CommandRunner runs one command in a directory.
type CommandRunner interface {
	Run(ctx context.Context, dir, name string, args ...string) (CommandResult, error)
}

// ExecRunner is the production CommandRunner over os/exec.
type ExecRunner struct{}

// Run executes the command, capturing stdout and stderr
// separately (tool diagnostics ride stderr; several tools
// print their verdicts there).
func (ExecRunner) Run(ctx context.Context, dir, name string, args ...string) (CommandResult, error) {
	cmd := exec.CommandContext(ctx, name, args...)
	cmd.Dir = dir
	var stdout, stderr bytes.Buffer
	cmd.Stdout = &stdout
	cmd.Stderr = &stderr
	err := cmd.Run()
	res := CommandResult{Stdout: stdout.Bytes(), Stderr: stderr.Bytes()}
	if err != nil {
		var exitErr *exec.ExitError
		if errors.As(err, &exitErr) {
			res.ExitCode = exitErr.ExitCode()
			return res, nil
		}
		return res, fmt.Errorf("packbuild: running %s: %w", name, err)
	}
	return res, nil
}

// tailText returns the last n bytes of a tool stream as text,
// for refusal messages that name what the tool said without
// flooding the record.
func tailText(b []byte, n int) string {
	s := strings.TrimSpace(string(b))
	if len(s) > n {
		s = s[len(s)-n:]
	}
	return s
}

// combinedText joins a result's streams for parsers that do
// not care which stream a line rode (Repomix prints its
// summary on stdout; verify_pack prints on stdout too, but a
// tool variation should not blind the parser).
func combinedText(res CommandResult) string {
	return string(res.Stdout) + "\n" + string(res.Stderr)
}
