package sandbox

import (
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"

	"criticworkbench/internal/config"
)

// GateSet is one language's gate commands, run as shell
// strings inside the guest's /workspace. Fetch runs once,
// inside the networked bake, to warm the dependency cache;
// Build, Lint, and Test run inside every network-less fork,
// before and after the candidate patch. An empty Lint or
// Test means that gate is recorded as skipped for the
// language; Build is the stage's first proof and the Go set
// refuses to exist without it (config validation).
type GateSet struct {
	Fetch string
	Build string
	Lint  string
	Test  string
}

// Gate names as they land on gate-run records.
const (
	GateBuild = "build"
	GateLint  = "lint"
	GateTest  = "test"
)

// gates returns the set's fork gates in run order.
func (g GateSet) gates() []struct{ name, cmd string } {
	return []struct{ name, cmd string }{
		{GateBuild, g.Build},
		{GateLint, g.Lint},
		{GateTest, g.Test},
	}
}

// Options is the stage's resolved configuration. Callers
// build it from internal/config with OptionsFromConfig; the
// stage itself stays free of the config module's whole
// surface.
type Options struct {
	ToolchainImage  string
	Caps            Caps // TimeoutSec carries the per-gate wall clock
	RunTimeout      time.Duration
	OutputTailBytes int
	MaxPatchBytes   int
	// GuestEnvAllow is the guest environment allowlist: the
	// only variable NAMES a caller may pass into a guest.
	// Empty means no host environment enters a guest, ever.
	GuestEnvAllow []string
	GateSets      map[string]GateSet
}

// OptionsFromConfig resolves the stage options from the
// workbench config: the caps verbatim, the Go gate set from
// the configured commands, the allowlist from its comma
// list.
func OptionsFromConfig(cfg config.Config) Options {
	return Options{
		ToolchainImage:  cfg.SandboxToolchainImage,
		Caps:            Caps{CPUs: cfg.SandboxCPUs, MemoryMB: cfg.SandboxMemoryMB, PIDLimit: cfg.SandboxPIDLimit, TimeoutSec: cfg.SandboxGateTimeoutSec},
		RunTimeout:      time.Duration(cfg.SandboxRunTimeoutSec) * time.Second,
		OutputTailBytes: cfg.SandboxOutputTailBytes,
		MaxPatchBytes:   cfg.SandboxMaxPatchBytes,
		GuestEnvAllow:   splitAllowlist(cfg.SandboxGuestEnvAllow),
		GateSets: map[string]GateSet{
			"go": {
				Fetch: cfg.SandboxGoFetchCmd,
				Build: cfg.SandboxGoBuildCmd,
				Lint:  cfg.SandboxGoLintCmd,
				Test:  cfg.SandboxGoTestCmd,
			},
		},
	}
}

func splitAllowlist(csv string) []string {
	var out []string
	for _, part := range strings.Split(csv, ",") {
		if name := strings.TrimSpace(part); name != "" {
			out = append(out, name)
		}
	}
	return out
}

// DetectLanguage names a repo's language from its marker
// files. Only "go" carries a built-in gate set in this
// lane; the other names exist so a configured gate set can
// claim them and an unconfigured one is refused by name,
// never silently treated as Go.
func DetectLanguage(repoDir string) string {
	for _, marker := range []struct{ file, lang string }{
		{"go.mod", "go"},
		{"Cargo.toml", "rust"},
		{"pubspec.yaml", "flutter"},
		{"package.json", "node"},
		{"pyproject.toml", "python"},
	} {
		if _, err := os.Stat(filepath.Join(repoDir, marker.file)); err == nil {
			return marker.lang
		}
	}
	return ""
}

// filterEnv applies the guest env allowlist to a caller's
// environment map: only allowlisted names pass, and the
// names that passed are returned for the diag line (names
// only; values never leave this function except into the
// guest spec).
func filterEnv(env map[string]string, allow []string) (map[string]string, []string) {
	if len(env) == 0 || len(allow) == 0 {
		return nil, nil
	}
	allowed := make(map[string]bool, len(allow))
	for _, name := range allow {
		allowed[name] = true
	}
	out := make(map[string]string)
	var names []string
	for name, value := range env {
		if allowed[name] {
			out[name] = value
			names = append(names, name)
		}
	}
	sort.Strings(names)
	return out, names
}
