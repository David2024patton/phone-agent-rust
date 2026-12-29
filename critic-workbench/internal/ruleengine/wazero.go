package ruleengine

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"strings"
	"sync/atomic"
	"time"

	"github.com/tetratelabs/wazero"
	"github.com/tetratelabs/wazero/api"

	"criticworkbench/internal/diag"
)

// Sentinel errors the bridge and the boot path classify on.
var (
	// ErrSHAMismatch: the .wasm on disk does not match the
	// configured pin. The engine refuses to run (spec 6.3,
	// fail closed).
	ErrSHAMismatch = errors.New("ruleengine: wasm sha256 does not match the configured pin")
	// ErrTimeout: one eval exceeded CRITIC_ENGINE_TIMEOUT_MS.
	ErrTimeout = errors.New("ruleengine: engine eval timed out")
	// ErrSnapshotTooLarge: the marshaled eval request exceeds
	// CRITIC_ENGINE_MAX_SNAPSHOT_BYTES.
	ErrSnapshotTooLarge = errors.New("ruleengine: eval request exceeds the snapshot byte cap")
)

// Engine is the loaded, hash verified wasm module. It is
// safe for concurrent use: the module is compiled once and
// instantiated per call, because a wasm instance is single
// threaded state.
type Engine struct {
	settings Settings
	log      *diag.Logger
	sha256   string
	runtime  wazero.Runtime
	compiled wazero.CompiledModule
	seq      atomic.Uint64
}

// LoadEngine reads the .wasm, verifies the SHA-256 pin when
// one is configured, and compiles the module in wazero
// interpreter mode (spec 2.4: the interpreter is the security
// decision, no JIT). No WASI is instantiated and the module
// declares no imports, so the engine gets zero host
// capabilities: no filesystem, no network, no environment.
func LoadEngine(ctx context.Context, settings Settings, log *diag.Logger) (*Engine, error) {
	if log == nil {
		log = diag.Discard("ruleengine")
	}
	data, err := os.ReadFile(settings.WasmPath)
	if err != nil {
		return nil, fmt.Errorf("ruleengine: read wasm: %w", err)
	}
	sum := sha256.Sum256(data)
	digest := hex.EncodeToString(sum[:])
	if settings.WasmSHA256 != "" && !strings.EqualFold(digest, strings.TrimSpace(settings.WasmSHA256)) {
		log.Refuse("ruleengine", "engine_sha256_mismatch",
			"rule engine refused to load: wasm digest does not match the configured pin",
			"path", settings.WasmPath, "expected_sha256", settings.WasmSHA256, "actual_sha256", digest)
		return nil, ErrSHAMismatch
	}
	pages := uint32(settings.MaxMemoryMB) * 1024 * 1024 / 65536
	rt := wazero.NewRuntimeWithConfig(ctx,
		wazero.NewRuntimeConfigInterpreter().
			WithMemoryLimitPages(pages).
			WithCloseOnContextDone(true))
	compiled, err := rt.CompileModule(ctx, data)
	if err != nil {
		_ = rt.Close(ctx)
		return nil, fmt.Errorf("ruleengine: compile wasm: %w", err)
	}
	return &Engine{settings: settings, log: log, sha256: digest, runtime: rt, compiled: compiled}, nil
}

// SHA256 returns the verified digest of the loaded module.
func (e *Engine) SHA256() string { return e.sha256 }

// Close releases the runtime.
func (e *Engine) Close(ctx context.Context) error {
	if e.runtime == nil {
		return nil
	}
	return e.runtime.Close(ctx)
}

// instantiate builds one fresh module instance for a call.
// Each instance gets a unique name: wazero refuses two live
// instances sharing the module's own name in one runtime.
func (e *Engine) instantiate(ctx context.Context) (api.Module, error) {
	name := fmt.Sprintf("critic-engine-%d", e.seq.Add(1))
	return e.runtime.InstantiateModule(ctx, e.compiled, wazero.NewModuleConfig().WithName(name))
}

// Eval runs one eval request JSON document through the
// engine and returns the raw result JSON. The result bytes
// are the engine's own serialization, which the parity test
// compares byte for byte against the native build.
func (e *Engine) Eval(ctx context.Context, requestJSON []byte) ([]byte, error) {
	if e.settings.MaxSnapshotBytes > 0 && len(requestJSON) > e.settings.MaxSnapshotBytes {
		return nil, ErrSnapshotTooLarge
	}
	return e.callWithInput(ctx, "eval_rules", requestJSON)
}

// SeedRules returns the engine's built-in seed pack as one
// JSON array, from the module's seed_rules export, so the
// host's rule store hydrates from the same source the
// engine itself carries.
func (e *Engine) SeedRules(ctx context.Context) ([]byte, error) {
	mod, err := e.instantiate(ctx)
	if err != nil {
		return nil, fmt.Errorf("ruleengine: instantiate for seed_rules: %w", err)
	}
	defer mod.Close(ctx)
	fn := mod.ExportedFunction("seed_rules")
	if fn == nil {
		return nil, errors.New("ruleengine: wasm exports no seed_rules function")
	}
	res, err := fn.Call(ctx)
	if err != nil {
		return nil, fmt.Errorf("ruleengine: seed_rules call: %w", err)
	}
	out, err := readPacked(ctx, mod, res[0])
	if err != nil {
		return nil, err
	}
	return out, nil
}

// callWithInput is the alloc / write / call / read / dealloc
// round trip of spec 2.5 for one input taking function.
func (e *Engine) callWithInput(ctx context.Context, fnName string, input []byte) ([]byte, error) {
	callCtx := ctx
	cancel := func() {}
	if e.settings.TimeoutMS > 0 {
		callCtx, cancel = context.WithTimeout(ctx, time.Duration(e.settings.TimeoutMS)*time.Millisecond)
	}
	defer cancel()

	mod, err := e.instantiate(callCtx)
	if err != nil {
		return nil, fmt.Errorf("ruleengine: instantiate: %w", err)
	}
	defer mod.Close(ctx)

	alloc := mod.ExportedFunction("alloc")
	dealloc := mod.ExportedFunction("dealloc")
	fn := mod.ExportedFunction(fnName)
	if alloc == nil || dealloc == nil || fn == nil {
		return nil, fmt.Errorf("ruleengine: wasm is missing an ABI export (alloc, dealloc, %s)", fnName)
	}
	res, err := alloc.Call(callCtx, uint64(len(input)))
	if err != nil {
		return nil, e.classify(callCtx, err, fnName)
	}
	inPtr := uint32(res[0])
	if !mod.Memory().Write(inPtr, input) {
		return nil, errors.New("ruleengine: input does not fit the module memory")
	}
	defer func() { _, _ = dealloc.Call(ctx, uint64(inPtr), uint64(len(input))) }()

	res, err = fn.Call(callCtx, uint64(inPtr), uint64(len(input)))
	if err != nil {
		return nil, e.classify(callCtx, err, fnName)
	}
	out, err := readPacked(callCtx, mod, res[0])
	if err != nil {
		return nil, err
	}
	return out, nil
}

// readPacked unpacks a (ptr << 32) | len result, copies the
// bytes out, and returns the buffer to the engine.
func readPacked(ctx context.Context, mod api.Module, packed uint64) ([]byte, error) {
	outPtr := uint32(packed >> 32)
	outLen := uint32(packed)
	raw, ok := mod.Memory().Read(outPtr, outLen)
	if !ok {
		return nil, errors.New("ruleengine: result pointer out of range")
	}
	out := append([]byte(nil), raw...)
	if dealloc := mod.ExportedFunction("dealloc"); dealloc != nil {
		_, _ = dealloc.Call(ctx, uint64(outPtr), uint64(outLen))
	}
	return out, nil
}

// classify maps a failed call to ErrTimeout when the call
// context deadline is what killed it.
func (e *Engine) classify(ctx context.Context, err error, fnName string) error {
	if errors.Is(ctx.Err(), context.DeadlineExceeded) || errors.Is(err, context.DeadlineExceeded) {
		return ErrTimeout
	}
	return fmt.Errorf("ruleengine: %s call: %w", fnName, err)
}
