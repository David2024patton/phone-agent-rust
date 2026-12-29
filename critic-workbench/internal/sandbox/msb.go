package sandbox

import (
	"context"
	"errors"
	"fmt"
	"os"
	"os/exec"
	"sort"
	"strconv"
	"strings"
	"time"
)

// This file is the Microsandbox engine: the Engine seam
// implemented against the msb CLI (0.8.4, the version the
// spike pinned and proved on ubuntu-server). All argv
// construction lives in the small builder functions at the
// bottom, so the landing's live CLI check touches one place.
//
// Why the CLI and not the Go SDK is recorded in the lane
// record: the SDK is a CGO FFI binding end to end and the
// workbench builds CGO_ENABLED=0. The CLI is also what the
// spike exercised verbatim: rm -f, ls, and the run flags
// (--net none, -c, -m, --rlimit, --timeout) are spike-proven
// forms for `msb run`.
//
// The create, snapshot, fork, and exec forms were NOT
// spike-proven: they were first built from the documented
// verb list, and the Lane F landing live check (exercising
// every builder against the real 0.8.4 binary on
// ubuntu-server) found four of the five refused by the CLI.
// The builders below carry the corrected, live-proven
// forms: create takes the image as its positional argument
// and the sandbox name via -n; snapshot create takes the
// sandbox via --sandbox; fork takes the child name via -n;
// exec takes the command after a -- separator. Create has
// no --rlimit flag (that flag exists only on `msb run`), so
// the nproc cap rides a --resource-conf document instead
// (see resourceConfYAML).

// CommandRunner runs one host command and reports its exit
// code. A non-zero exit is data, returned as exitCode with a
// nil error; err is non-nil only when the command could not
// be run at all (missing binary, context kill).
type CommandRunner func(ctx context.Context, name string, args ...string) (stdout, stderr []byte, exitCode int, err error)

// OSCommandRunner is the production CommandRunner over
// os/exec. The guest never sees the host environment through
// this path either: the runner's own environment is the
// server process's, and guest env travels as explicit msb
// arguments the orchestrator allowlisted.
func OSCommandRunner(ctx context.Context, name string, args ...string) ([]byte, []byte, int, error) {
	cmd := exec.CommandContext(ctx, name, args...)
	var outBuf, errBuf strings.Builder
	cmd.Stdout = &outBuf
	cmd.Stderr = &errBuf
	err := cmd.Run()
	if err != nil {
		if ctx.Err() != nil {
			return []byte(outBuf.String()), []byte(errBuf.String()), -1, ctx.Err()
		}
		var exitErr *exec.ExitError
		if errors.As(err, &exitErr) {
			return []byte(outBuf.String()), []byte(errBuf.String()), exitErr.ExitCode(), nil
		}
		return []byte(outBuf.String()), []byte(errBuf.String()), -1, err
	}
	return []byte(outBuf.String()), []byte(errBuf.String()), 0, nil
}

// MSBEngine drives one msb binary. The zero value is not
// usable; build it with NewMSBEngine.
type MSBEngine struct {
	path string
	run  CommandRunner
	// resourceConfFile materializes the create-time resource
	// document (see resourceConfYAML) and returns its path
	// plus a cleanup that removes it. A field, defaulted by
	// NewMSBEngine, so tests can pin the path the argv
	// carries instead of chasing a random temp name.
	resourceConfFile func(caps Caps) (string, func(), error)
}

// NewMSBEngine builds the engine over the msb binary at path
// ("msb" for a PATH lookup). A nil runner selects
// OSCommandRunner; tests pass a recording runner.
func NewMSBEngine(path string, run CommandRunner) *MSBEngine {
	if strings.TrimSpace(path) == "" {
		path = "msb"
	}
	if run == nil {
		run = OSCommandRunner
	}
	return &MSBEngine{path: path, run: run, resourceConfFile: writeResourceConfFile}
}

// writeResourceConfFile is the production resourceConfFile:
// it writes the caps' resource document to a private temp
// file for one create call to read, and the cleanup removes
// it once the call settles (msb copies the values into the
// sandbox's own configuration at create; the file is an
// input, not a handle). A caps set with no PID limit writes
// nothing and returns an empty path.
func writeResourceConfFile(caps Caps) (string, func(), error) {
	doc := resourceConfYAML(caps)
	if doc == "" {
		return "", func() {}, nil
	}
	f, err := os.CreateTemp("", "ccw-sandbox-resources-*.yaml")
	if err != nil {
		return "", nil, fmt.Errorf("sandbox: writing the resource config: %w", err)
	}
	if _, err := f.WriteString(doc); err != nil {
		_ = f.Close()
		_ = os.Remove(f.Name())
		return "", nil, fmt.Errorf("sandbox: writing the resource config: %w", err)
	}
	if err := f.Close(); err != nil {
		_ = os.Remove(f.Name())
		return "", nil, fmt.Errorf("sandbox: closing the resource config: %w", err)
	}
	return f.Name(), func() { _ = os.Remove(f.Name()) }, nil
}

// Name implements Engine.
func (e *MSBEngine) Name() string { return "microsandbox" }

// Version implements Engine: `msb --version`, parsed to the
// bare version ("0.8.4").
func (e *MSBEngine) Version(ctx context.Context) (string, error) {
	stdout, stderr, code, err := e.run(ctx, e.path, versionArgs()...)
	if err != nil {
		return "", fmt.Errorf("%w: running %s --version: %v", ErrUnavailable, e.path, err)
	}
	if code != 0 {
		return "", fmt.Errorf("%w: %s --version exited %d: %s", ErrUnavailable, e.path, code, strings.TrimSpace(string(stderr)))
	}
	return parseVersion(string(stdout)), nil
}

func parseVersion(out string) string {
	fields := strings.Fields(out)
	if len(fields) == 0 {
		return ""
	}
	return strings.TrimPrefix(fields[len(fields)-1], "v")
}

// Create implements Engine.
func (e *MSBEngine) Create(ctx context.Context, spec CreateSpec) error {
	conf, cleanup, err := e.resourceConfFile(spec.Caps)
	if err != nil {
		return err
	}
	defer cleanup()
	return e.checked(ctx, "create sandbox "+spec.Name, createArgs(spec, conf)...)
}

// Snapshot implements Engine.
func (e *MSBEngine) Snapshot(ctx context.Context, sandbox, group string) error {
	return e.checked(ctx, "snapshot "+group, snapshotArgs(sandbox, group)...)
}

// SnapshotGroupExists implements Engine: `msb snapshot
// list`, parsed conservatively like List.
func (e *MSBEngine) SnapshotGroupExists(ctx context.Context, group string) (bool, error) {
	stdout, stderr, code, err := e.run(ctx, e.path, snapshotListArgs()...)
	if err != nil {
		return false, fmt.Errorf("%w: running %s snapshot list: %v", ErrUnavailable, e.path, err)
	}
	if code != 0 {
		return false, fmt.Errorf("%w: %s snapshot list exited %d: %s", ErrUnavailable, e.path, code, strings.TrimSpace(string(stderr)))
	}
	for _, name := range parseSnapshotList(string(stdout)) {
		if name == group {
			return true, nil
		}
	}
	return false, nil
}

// RemoveSnapshotGroup implements Engine: `msb snapshot
// remove -a`, the whole-group form (a bare remove is never
// implied by the CLI; -a is what frees the name).
func (e *MSBEngine) RemoveSnapshotGroup(ctx context.Context, group string) error {
	return e.checked(ctx, "remove snapshot group "+group, snapshotRemoveArgs(group)...)
}

// parseSnapshotList takes the group names out of `msb
// snapshot list` output: the first field of each row,
// skipping the header row and the empty-output sentence.
func parseSnapshotList(out string) []string {
	var names []string
	for _, line := range strings.Split(out, "\n") {
		fields := strings.Fields(line)
		if len(fields) == 0 {
			continue
		}
		if fields[0] == "NAME" || strings.Contains(strings.ToLower(line), "no snapshot groups") {
			continue
		}
		names = append(names, fields[0])
	}
	return names
}

// Fork implements Engine. The msb fork inherits the source's
// shape; the stage creates bases at the stage caps, so the
// inherited shape is the configured one (see engine.go).
//
// One caveat the landing live check proved against the
// real CLI: a fork is a copy-on-write child of a RUNNING
// sandbox and inherits its host-backed resources (proxy,
// TLS, and secret bindings), and the CLI refuses the fork
// when the source carries any of those without explicit
// compatible authorization. That refusal is the engine
// working as designed, not a defect, and it is why the
// stage never forks a live sandbox: its candidates come
// from ForkSnapshot, a fresh create out of the durable
// snapshot, which inherits nothing. Fork stays on the seam
// for callers whose sources are known clean; a refusal
// surfaces here as an ordinary checked error.
func (e *MSBEngine) Fork(ctx context.Context, source, name string, caps Caps) error {
	return e.checked(ctx, "fork "+name, forkArgs(source, name)...)
}

// ForkSnapshot implements Engine.
func (e *MSBEngine) ForkSnapshot(ctx context.Context, group string, spec CreateSpec) error {
	conf, cleanup, err := e.resourceConfFile(spec.Caps)
	if err != nil {
		return err
	}
	defer cleanup()
	return e.checked(ctx, "create from snapshot "+group, forkSnapshotArgs(group, spec, conf)...)
}

// Exec implements Engine. The per-exec timeout rides the
// context: the runner kills the CLI at the deadline, and a
// deadline kill reports TimedOut with exit code -1.
func (e *MSBEngine) Exec(ctx context.Context, spec ExecSpec) (ExecResult, error) {
	if spec.Timeout > 0 {
		var cancel context.CancelFunc
		ctx, cancel = context.WithTimeout(ctx, spec.Timeout)
		defer cancel()
	}
	start := time.Now()
	stdout, stderr, code, err := e.run(ctx, e.path, execArgs(spec)...)
	res := ExecResult{
		ExitCode: code,
		Stdout:   string(stdout),
		Stderr:   string(stderr),
		Duration: time.Since(start),
	}
	if err != nil {
		if errors.Is(err, context.DeadlineExceeded) || ctx.Err() == context.DeadlineExceeded {
			res.TimedOut = true
			res.ExitCode = -1
			return res, nil
		}
		return res, fmt.Errorf("sandbox: exec in %s could not run: %w", spec.Sandbox, err)
	}
	return res, nil
}

// Destroy implements Engine: `msb rm -f`, spike-verbatim.
// An already-absent sandbox is success (the CLI answers a
// not-found error, which the stage treats as destroyed).
func (e *MSBEngine) Destroy(ctx context.Context, name string) error {
	_, stderr, code, err := e.run(ctx, e.path, destroyArgs(name)...)
	if err != nil {
		return fmt.Errorf("sandbox: destroy %s could not run: %w", name, err)
	}
	if code != 0 && !looksAbsent(string(stderr)) {
		return fmt.Errorf("sandbox: destroy %s exited %d: %s", name, code, strings.TrimSpace(string(stderr)))
	}
	return nil
}

func looksAbsent(stderr string) bool {
	lower := strings.ToLower(stderr)
	return strings.Contains(lower, "not found") || strings.Contains(lower, "no such sandbox")
}

// List implements Engine: `msb ls`, spike-verbatim. The
// parser is conservative: it takes the first field of each
// line as the name and skips the empty-output sentence and a
// header row, so the orphan reaper (which matches stage
// names exactly) never acts on a misparsed line.
func (e *MSBEngine) List(ctx context.Context) ([]SandboxInfo, error) {
	stdout, stderr, code, err := e.run(ctx, e.path, listArgs()...)
	if err != nil {
		return nil, fmt.Errorf("%w: running %s ls: %v", ErrUnavailable, e.path, err)
	}
	if code != 0 {
		return nil, fmt.Errorf("%w: %s ls exited %d: %s", ErrUnavailable, e.path, code, strings.TrimSpace(string(stderr)))
	}
	return parseList(string(stdout)), nil
}

func parseList(out string) []SandboxInfo {
	var infos []SandboxInfo
	for _, line := range strings.Split(out, "\n") {
		fields := strings.Fields(line)
		if len(fields) == 0 {
			continue
		}
		if fields[0] == "NAME" || strings.Contains(strings.ToLower(line), "no sandboxes") {
			continue
		}
		info := SandboxInfo{Name: fields[0]}
		if len(fields) > 1 {
			info.Image = fields[1]
		}
		if len(fields) > 2 {
			info.State = fields[2]
		}
		infos = append(infos, info)
	}
	return infos
}

func (e *MSBEngine) checked(ctx context.Context, what string, args ...string) error {
	_, stderr, code, err := e.run(ctx, e.path, args...)
	if err != nil {
		return fmt.Errorf("sandbox: %s could not run: %w", what, err)
	}
	if code != 0 {
		return fmt.Errorf("sandbox: %s exited %d: %s", what, code, strings.TrimSpace(string(stderr)))
	}
	return nil
}

// argv builders. Kept pure and separate so tests pin them
// and the landing's live check reads one place.

func versionArgs() []string { return []string{"--version"} }

func destroyArgs(name string) []string { return []string{"rm", "-f", name} }

func listArgs() []string { return []string{"ls"} }

func snapshotListArgs() []string { return []string{"snapshot", "list"} }

func snapshotRemoveArgs(group string) []string { return []string{"snapshot", "remove", "-a", group} }

func snapshotArgs(sandbox, group string) []string {
	// The sandbox is the --sandbox flag and the group is
	// the one positional argument; two positionals are
	// refused by the real CLI (landing live check).
	return []string{"snapshot", "create", "--full", "--sandbox", sandbox, group}
}

func forkArgs(source, name string) []string {
	// The child name rides -n; a second positional is
	// refused by the real CLI (landing live check).
	return []string{"fork", "-n", name, source}
}

// createArgs builds the live-proven create form: the name
// rides -n and the image is the positional argument (there
// is no --image flag on the real CLI). resourceConf is the
// path of the caps' resource document, or "" when the caps
// carry nothing for it (see resourceConfYAML).
func createArgs(spec CreateSpec, resourceConf string) []string {
	args := []string{"create", "-n", spec.Name}
	args = append(args, shapeArgs(spec.Caps)...)
	args = append(args, networkArgs(spec.Network)...)
	args = append(args, volumeArgs(spec.Volumes)...)
	args = append(args, envArgs(spec.Env)...)
	if resourceConf != "" {
		args = append(args, "--resource-conf", resourceConf)
	}
	return append(args, spec.Image)
}

func forkSnapshotArgs(group string, spec CreateSpec, resourceConf string) []string {
	args := []string{"create", "-n", spec.Name, "--from-snapshot", group}
	args = append(args, shapeArgs(spec.Caps)...)
	args = append(args, networkArgs(spec.Network)...)
	args = append(args, volumeArgs(spec.Volumes)...)
	args = append(args, envArgs(spec.Env)...)
	if resourceConf != "" {
		args = append(args, "--resource-conf", resourceConf)
	}
	return args
}

func execArgs(spec ExecSpec) []string {
	// The command rides after a -- separator; without it
	// the real CLI refuses the first command word as an
	// unexpected argument (landing live check).
	args := []string{"exec"}
	args = append(args, envArgs(spec.Env)...)
	args = append(args, spec.Sandbox, "--")
	args = append(args, spec.Argv...)
	return args
}

func shapeArgs(caps Caps) []string {
	// Only the CPU and memory caps have create flags. The
	// PID cap has none: it rides the resource document
	// (resourceConfYAML), never a --rlimit pair here.
	return []string{"-c", strconv.Itoa(caps.CPUs), "-m", memoryArg(caps.MemoryMB)}
}

// resourceConfYAML renders the unwrapped resource document
// `msb create` accepts through --resource-conf: the one
// scoped config surface on the create verb that carries
// rlimits (the accepted fields are cpus, memory,
// max_duration, idle_timeout, rlimits). The rlimits value
// is a sequence of soft/hard entries; hard equals soft,
// the stage's single configured bound. The shape and the
// enforcement are live-proven against the real 0.8.4
// binary (landing live check): a guest exec reads the
// nproc limit back in /proc/self/limits, and a non-root
// guest process is refused at the cap. An empty string
// means the caps carry no PID limit and no document (and
// no --resource-conf flag) is produced.
func resourceConfYAML(caps Caps) string {
	if caps.PIDLimit <= 0 {
		return ""
	}
	return fmt.Sprintf("rlimits:\n  - resource: nproc\n    soft: %d\n    hard: %d\n", caps.PIDLimit, caps.PIDLimit)
}

// memoryArg renders the spike's proven size forms: whole
// gibibytes as "4G", anything else as mebibytes "512M".
func memoryArg(mb int) string {
	if mb > 0 && mb%1024 == 0 {
		return strconv.Itoa(mb/1024) + "G"
	}
	return strconv.Itoa(mb) + "M"
}

func networkArgs(policy NetworkPolicy) []string {
	if policy == NetworkNone {
		return []string{"--net", "none"}
	}
	return nil
}

func volumeArgs(volumes []VolumeMount) []string {
	var args []string
	for _, v := range volumes {
		spec := v.Volume + ":" + v.Path
		if v.ReadOnly {
			spec += ":ro"
		}
		args = append(args, "--volume", spec)
	}
	return args
}

// envArgs renders the guest environment as explicit pairs,
// sorted so argv is deterministic. Values travel here and
// nowhere else: not into diag lines, not into records.
func envArgs(env map[string]string) []string {
	if len(env) == 0 {
		return nil
	}
	keys := make([]string, 0, len(env))
	for k := range env {
		keys = append(keys, k)
	}
	sort.Strings(keys)
	args := make([]string, 0, len(keys)*2)
	for _, k := range keys {
		args = append(args, "--env", k+"="+env[k])
	}
	return args
}
