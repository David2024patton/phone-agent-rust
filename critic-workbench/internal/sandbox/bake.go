package sandbox

import (
	"context"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
)

// ImageBaker builds the per-repo baked image: the toolchain
// image plus the target repo at /workspace, loaded into the
// engine's image store. Baking the repo in (instead of
// mounting it) is the spike's design finding: forks refuse
// host directory mounts without a dangerously named inherit
// flag, so no stage path ever mounts a host directory.
type ImageBaker interface {
	Bake(ctx context.Context, toolchainImage, repoDir, tag string) error
}

// CLIBaker is the production ImageBaker: docker build of a
// generated two-line Dockerfile, then `docker save` piped
// into `msb load`, the spike's proven load path. The pipe
// runs through Pipe, a variable so tests can stand in for
// it; the build runs through Run, the same exec seam shape
// as the engine's.
type CLIBaker struct {
	MSBPath string
	Run     CommandRunner
	Pipe    func(ctx context.Context, fromName string, fromArgs []string, toName string, toArgs []string) error
}

// NewCLIBaker builds the production baker over the msb
// binary at msbPath.
func NewCLIBaker(msbPath string) *CLIBaker {
	if strings.TrimSpace(msbPath) == "" {
		msbPath = "msb"
	}
	return &CLIBaker{MSBPath: msbPath, Run: OSCommandRunner, Pipe: osPipe}
}

// bakeDockerfile renders the baked image's Dockerfile: the
// toolchain image, the repo copied to /workspace, nothing
// else. The repo's own files decide the rest.
func bakeDockerfile(toolchainImage string) string {
	return "FROM " + toolchainImage + "\nCOPY . /workspace\nWORKDIR /workspace\n"
}

// Bake implements ImageBaker.
func (b *CLIBaker) Bake(ctx context.Context, toolchainImage, repoDir, tag string) error {
	dir, err := os.MkdirTemp("", "ccw-sandbox-bake-")
	if err != nil {
		return fmt.Errorf("sandbox: bake temp dir: %w", err)
	}
	defer os.RemoveAll(dir)
	dockerfile := filepath.Join(dir, "Dockerfile")
	if err := os.WriteFile(dockerfile, []byte(bakeDockerfile(toolchainImage)), 0o644); err != nil {
		return fmt.Errorf("sandbox: write bake Dockerfile: %w", err)
	}
	_, stderr, code, err := b.Run(ctx, "docker", "build", "-t", tag, "-f", dockerfile, repoDir)
	if err != nil {
		return fmt.Errorf("%w: docker build could not run: %v", ErrUnavailable, err)
	}
	if code != 0 {
		return fmt.Errorf("sandbox: docker build of %s exited %d: %s", tag, code, Tail(strings.TrimSpace(string(stderr)), 1024))
	}
	if err := b.Pipe(ctx, "docker", []string{"save", tag}, b.MSBPath, []string{"load", "-t", tag}); err != nil {
		return fmt.Errorf("%w: loading %s into the sandbox image store: %v", ErrUnavailable, tag, err)
	}
	return nil
}

// osPipe runs fromName with its stdout wired into toName's
// stdin through an io.Pipe (closed explicitly once the
// producer settles, so the consumer sees a clean EOF), and
// reports the first failure of either side.
func osPipe(ctx context.Context, fromName string, fromArgs []string, toName string, toArgs []string) error {
	from := exec.CommandContext(ctx, fromName, fromArgs...)
	to := exec.CommandContext(ctx, toName, toArgs...)
	r, w := io.Pipe()
	from.Stdout = w
	to.Stdin = r
	if err := from.Start(); err != nil {
		return err
	}
	if err := to.Start(); err != nil {
		_ = from.Wait()
		return err
	}
	fromErr := from.Wait()
	_ = w.Close()
	toErr := to.Wait()
	if fromErr != nil {
		return fromErr
	}
	return toErr
}
