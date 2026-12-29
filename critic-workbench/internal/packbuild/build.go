package packbuild

// The Builder: one Build runs the whole pack pipeline over a
// checkout and stores the finished bundle. Stages, in order:
// hygiene (.gitignore), recon, mode preparation (include
// set, slice roots, mode context), truth and rubric, the
// combined instructions with the secret scrub, the Repomix
// mode pack, slicing (slice_pack.py plus one Repomix run per
// slice config), verify_pack integrity, and the store. Any
// stage's failure refuses the build with its reason and
// stores nothing.

import (
	"context"
	"fmt"
	"os"
	"path/filepath"
	"sort"
	"strings"
	"time"

	"criticworkbench/internal/config"
	"criticworkbench/internal/diag"
	"criticworkbench/internal/idgen"
)

// Builder builds pack bundles. Construct it with NewBuilder;
// the zero value is not usable.
type Builder struct {
	cfg   config.Config
	log   *diag.Logger
	probe *prober
	store BundleStore
	now   func() time.Time
}

// NewBuilder builds a Builder over the server config, the
// diag logger, the exec seam (nil means the real os/exec
// runner), and the bundle store (nil means an in-memory
// store, bundles living for the process lifetime only).
func NewBuilder(cfg config.Config, log *diag.Logger, run CommandRunner, store BundleStore) *Builder {
	if run == nil {
		run = ExecRunner{}
	}
	if store == nil {
		store = NewMemStore()
	}
	if log == nil {
		log = diag.New("packbuild")
	}
	return &Builder{
		cfg:   cfg,
		log:   log,
		probe: &prober{cfg: cfg, run: run, log: log},
		store: store,
		now:   time.Now,
	}
}

// Store returns the bundle store the builder writes to (the
// doors read manifests back through it).
func (b *Builder) Store() BundleStore { return b.store }

// Configured reports whether the pack tools are usable on
// this server: the scripts directory is named in config and
// both canonical scripts are in it. The doors answer
// unconfigured from this check; nothing else in the server
// depends on it.
func (b *Builder) Configured() error {
	dir := strings.TrimSpace(b.cfg.AuditPackScriptsDir)
	if dir == "" {
		return fmt.Errorf("%w: CRITIC_AUDIT_PACK_SCRIPTS_DIR is not set", ErrUnconfigured)
	}
	for _, name := range []string{"slice_pack.py", "verify_pack.py"} {
		info, err := os.Stat(filepath.Join(dir, name))
		if err != nil || info.IsDir() {
			return fmt.Errorf("%w: %s is not in the configured scripts directory %s", ErrUnconfigured, name, dir)
		}
	}
	return nil
}

// scriptPath joins the configured scripts directory with one
// script name.
func (b *Builder) scriptPath(name string) string {
	return filepath.Join(b.cfg.AuditPackScriptsDir, name)
}

// runTool runs one long tool (Repomix, slice_pack,
// verify_pack) under the configured tool timeout.
func (b *Builder) runTool(ctx context.Context, dir, name string, args ...string) (CommandResult, error) {
	tctx, cancel := context.WithTimeout(ctx, b.cfg.PackToolTimeout())
	defer cancel()
	res, err := b.probe.run.Run(tctx, dir, name, args...)
	if err != nil && tctx.Err() == context.DeadlineExceeded {
		return res, toolFailedf("%s exceeded the %ds tool cap", name, b.cfg.PackToolTimeoutSec)
	}
	return res, err
}

// runRepomix runs Repomix (the configured command line) with
// extra arguments in the checkout.
func (b *Builder) runRepomix(ctx context.Context, dir string, extra ...string) (CommandResult, error) {
	argv := repomixArgv(b.cfg)
	args := append(append([]string{}, argv[1:]...), extra...)
	return b.runTool(ctx, dir, argv[0], args...)
}

// Build runs the full pipeline for one request and returns
// the stored bundle's manifest.
func (b *Builder) Build(ctx context.Context, req Request) (Manifest, error) {
	start := b.now().UTC()
	fail := func(stage string, err error) (Manifest, error) {
		b.log.Refuse("packbuild", "build_refused", "pack build refused at "+stage, "mode", string(req.Mode), "reason", err.Error())
		return Manifest{}, err
	}
	if !req.Mode.Valid() {
		return fail("validate", badRequestf("mode %q is not one of FULL_REPO, KERNEL, DIFF, SLICE", req.Mode))
	}
	if req.SliceBudget <= 0 {
		return fail("validate", badRequestf("slice budget = %d, must be positive", req.SliceBudget))
	}
	if req.Mode == ModeKernel && strings.TrimSpace(req.KernelName) == "" {
		return fail("validate", badRequestf("KERNEL mode needs a kernel name"))
	}
	if req.Mode == ModeSlice && len(req.Paths) == 0 {
		return fail("validate", badRequestf("SLICE mode needs at least one path"))
	}
	dir := filepath.Clean(req.CheckoutDir)
	info, err := os.Stat(dir)
	if err != nil || !info.IsDir() {
		return fail("validate", badRequestf("checkout %q is not a readable directory", req.CheckoutDir))
	}
	if req.Mode == ModeSlice {
		// Containment: the slicer walks whatever paths it
		// is handed, so a requested path outside the
		// checkout would pack another tree into the bundle.
		// normalizeSliceInclude checks again as a second
		// wall.
		for _, p := range req.Paths {
			if err := validateSlicePath(dir, p); err != nil {
				return fail("validate", err)
			}
		}
	}
	if err := b.Configured(); err != nil {
		return fail("configured", err)
	}
	b.log.Info("packbuild", "build_start", "pack build started", "mode", string(req.Mode), "slice_budget", req.SliceBudget, "checkout", dir)

	// Hygiene first, before any git listing: .audit-packs/
	// belongs in the checkout's .gitignore.
	if _, err := ensureAuditPacksIgnored(dir); err != nil {
		return fail("gitignore", err)
	}
	auditDir := filepath.Join(dir, ".audit-packs")
	if err := os.MkdirAll(auditDir, 0o755); err != nil {
		return fail("gitignore", fmt.Errorf("packbuild: creating .audit-packs: %w", err))
	}

	f := b.probe.recon(ctx, dir)
	tracked := b.probe.gitTrackedFiles(ctx, dir)
	m := Manifest{
		FormatVersion: ManifestFormatVersion,
		Mode:          req.Mode,
		KernelName:    req.KernelName,
		BaseRef:       req.BaseRef,
		Paths:         req.Paths,
		SourceCommit:  f.Commit,
		SourceStamp:   f.ShortCommit,
		Branch:        f.Branch,
		DirtyFiles:    f.DirtyCount,
		SliceBudget:   req.SliceBudget,
		CreatedAt:     start,
	}
	if !f.HasGit {
		m.SourceStamp = "NO_GIT"
	}

	// Mode preparation: include set, slice roots, mode
	// context, and the mode pack plan.
	var include, roots []string
	var modeContext string
	plan, err := b.prepareMode(ctx, dir, auditDir, req, f, tracked, &m)
	if err != nil {
		return fail("mode", err)
	}
	include, roots, modeContext = plan.include, plan.roots, plan.modeContext
	m.ModeBudget = plan.modeBudget
	m.IncludeFiles = include

	// Truth and rubric.
	truth := renderTruth(f, start, b.cfg.PackCheckTimeoutSec)
	if err := os.WriteFile(filepath.Join(auditDir, "BUILD_AND_TEST_TRUTH.md"), []byte(truth), 0o644); err != nil {
		return fail("truth", fmt.Errorf("packbuild: writing build truth: %w", err))
	}
	rubric, preserved, rubricOverage := buildRubric(dir, f, req.Mode, start)
	if preserved {
		m.Notes = append(m.Notes, "AUDIT_RUBRIC: existing human Intentional Design / Do Not Flag notes preserved verbatim")
	}
	if rubricOverage > 0 {
		m.Notes = append(m.Notes, fmt.Sprintf("AUDIT_RUBRIC: preserved human notes alone exceed the %d line rubric cap by %d lines; they are kept whole (preservation outranks the cap)", rubricLineCap, rubricOverage))
	}
	if err := os.WriteFile(filepath.Join(dir, "AUDIT_RUBRIC.md"), []byte(rubric), 0o644); err != nil {
		return fail("rubric", fmt.Errorf("packbuild: writing rubric: %w", err))
	}

	// Combined instructions, then the mandatory scrub.
	combinedRaw := assembleCombined(rubric, truth, modeContext)
	combined, scrub := scrubText(combinedRaw)
	m.Scrub = scrub
	if scrub.Fired {
		b.log.Warn("packbuild", "scrub_fired", "pre-pack secret scrub replaced credential-shaped text in the combined instructions", "replacements", scrub.Replacements, "patterns", strings.Join(scrub.Patterns, ","))
		m.Notes = append(m.Notes, fmt.Sprintf("secret scrub fired: %d replacement(s) across %s", scrub.Replacements, strings.Join(scrub.Patterns, ", ")))
	}
	if err := os.WriteFile(filepath.Join(auditDir, "COMBINED_INSTRUCTIONS.md"), []byte(combined), 0o644); err != nil {
		return fail("combined", fmt.Errorf("packbuild: writing combined instructions: %w", err))
	}

	// The mode pack.
	packFiles, err := b.runModePack(ctx, dir, auditDir, req, f, plan, &m)
	if err != nil {
		return fail("pack", err)
	}
	m.PackFiles = packFiles
	b.log.Info("packbuild", "mode_pack_done", "mode pack written", "files", strings.Join(packFiles, ","))

	// Slicing: the slicer counts and writes configs; this
	// module runs Repomix per slice config.
	sliceData, err := b.runSlicing(ctx, dir, auditDir, req, roots)
	if err != nil {
		return fail("slice", err)
	}
	m.Oversize = sliceData.Oversize
	if len(sliceData.Oversize) > 0 {
		m.Notes = append(m.Notes, fmt.Sprintf("%d file(s) exceeded the slice budget and are in no slice (named in the manifest's oversize list)", len(sliceData.Oversize)))
	}
	b.log.Info("packbuild", "slices_done", "slices packed", "slices", len(sliceData.Slices), "oversize", len(sliceData.Oversize))

	// Verify: integrity only. Lane C owns calibration.
	verifyRec, slices, err := b.runVerify(ctx, dir, req, f, plan, sliceData, packFiles)
	if err != nil {
		return fail("verify", err)
	}
	m.Verify = verifyRec
	m.Slices = slices
	m.SliceCount = len(slices)
	b.log.Verdict("packbuild", "verify_passed", "verify_pack passed the bundle", "slice_verdict", verifyRec.SliceVerdict, "mode_pack_verdict", verifyRec.ModePackVerdict, "counting", verifyRec.Counting)

	// Store the finished bundle, and nothing before this
	// point: a failed build stores no partial bundle.
	files, err := collectBundleFiles(dir, auditDir, packFiles, sliceData)
	if err != nil {
		return fail("collect", err)
	}
	files["COMBINED_INSTRUCTIONS.md"] = []byte(combined)
	files["BUILD_AND_TEST_TRUTH.md"] = []byte(truth)
	// Final secret scan over EVERY file the bundle will
	// store, not only the pack outputs runVerify scanned:
	// the truth file quotes raw tool output (a failed check's
	// detail can quote a credential-shaped source line), and
	// the slim header and kernel context are stored texts
	// too. A credential shape in any stored file refuses the
	// bundle, exactly as the pack scan refuses.
	storedNames := make([]string, 0, len(files))
	for name := range files {
		storedNames = append(storedNames, name)
	}
	sort.Strings(storedNames)
	for _, name := range storedNames {
		if rec := detectSecrets(string(files[name])); rec.Fired {
			return fail("collect", fmt.Errorf("%w: bundle file %s contains credential-shaped text (patterns: %s); refusing to store the bundle", ErrVerifyFailed, name, strings.Join(rec.Patterns, ", ")))
		}
	}
	m.ID = idgen.NewPrefixedID("pack")
	if err := b.store.Put(m, files); err != nil {
		return fail("store", fmt.Errorf("packbuild: storing bundle: %w", err))
	}
	stored, err := b.store.Get(m.ID)
	if err != nil {
		return fail("store", fmt.Errorf("packbuild: reading back the stored bundle: %w", err))
	}
	b.log.Info("packbuild", "bundle_stored", "pack bundle stored", "bundle", stored.ID, "slices", stored.SliceCount, "files", len(stored.Files))
	return stored, nil
}

// modePlan is one mode's preparation: everything the later
// stages need that differs by mode.
type modePlan struct {
	include     []string
	roots       []string
	modeContext string
	modeBudget  int
	// packFilePath and packConfig describe the isolated mode
	// pack (empty for FULL_REPO, whose pack runs its own
	// course in runModePack).
	packFilePath string
	packConfig   *repomixConfig
}

// prepareMode computes the mode's include set, slice roots,
// and mode context, writing any mode files (KERNEL_CONTEXT
// for KERNEL mode) into the checkout's pack area.
func (b *Builder) prepareMode(ctx context.Context, dir, auditDir string, req Request, f reconFacts, tracked []string, m *Manifest) (modePlan, error) {
	var plan modePlan
	switch req.Mode {
	case ModeFullRepo:
		plan.modeBudget = b.cfg.PackFullRepoBudgetTokens
		plan.roots = topLevelRoots(append(append([]string{}, tracked...), b.probe.gitUntrackedFiles(ctx, dir)...))
		if len(plan.roots) == 0 {
			plan.roots = f.TopDirs
		}
		if len(plan.roots) == 0 {
			return plan, badRequestf("FULL_REPO mode found no files in the checkout")
		}
	case ModeKernel:
		plan.modeBudget = b.cfg.PackKernelBudgetTokens
		included, missing := findKernelFiles(tracked, req.KernelName)
		if len(included) == 0 {
			return plan, badRequestf("kernel %q was not found in the checkout", req.KernelName)
		}
		scanned := readFilesText(dir, included, 256*1024)
		kernelCtx := renderKernelContext(req.KernelName, f, included, missing, scanned, m.CreatedAt)
		if err := os.WriteFile(filepath.Join(auditDir, "KERNEL_CONTEXT.md"), []byte(kernelCtx), 0o644); err != nil {
			return plan, fmt.Errorf("packbuild: writing kernel context: %w", err)
		}
		plan.modeContext = kernelContextForCombined(kernelCtx, dir, auditDir)
		plan.include = included
		plan.roots = included
		filePath := ".audit-packs/kernel-" + kernelSlug(req.KernelName) + ".xml"
		cfgObj := isolatedConfig(filePath, plan.modeBudget, false, false, included)
		plan.packFilePath = filePath
		plan.packConfig = &cfgObj
	case ModeDiff:
		plan.modeBudget = b.cfg.PackDiffBudgetTokens
		if !f.HasGit {
			return plan, badRequestf("DIFF mode needs a git checkout")
		}
		df, err := b.probe.computeDiff(ctx, dir, req.BaseRef, tracked)
		if err != nil {
			return plan, err
		}
		if len(df.Files) == 0 {
			if !req.AllowEmptyDiff {
				return plan, badRequestf("DIFF mode found no changed files against %s", df.Base)
			}
			// The empty change set is the requested answer
			// (Lane K's same-head incremental run): the pack
			// carries the instructions and the rubric, and
			// the mode context states the empty set plainly
			// so no reader mistakes it for a full pass. The
			// rubric file is written after prepareMode and
			// before the mode pack and slicing run, so it is
			// a valid include and root by then.
			m.Notes = append(m.Notes, "CHANGE_DIFF empty: no changed files against "+df.Base+"; the pack carries the instructions and the rubric only")
			plan.modeContext = "## CHANGE_DIFF\n\nBase: " + df.Base + "\n\nNo changed files: the change set against the base is empty.\n"
			plan.include = []string{"AUDIT_RUBRIC.md"}
			plan.roots = []string{"AUDIT_RUBRIC.md"}
			cfgObj := isolatedConfig(".audit-packs/audit-diff.xml", plan.modeBudget, true, true, plan.include)
			cfgObj.Output.Git = &repomixGit{IncludeLogs: true, IncludeLogsCount: 10}
			plan.packFilePath = ".audit-packs/audit-diff.xml"
			plan.packConfig = &cfgObj
			return plan, nil
		}
		if df.Truncated {
			m.Notes = append(m.Notes, "CHANGE_DIFF truncated at the configured token cap")
		}
		plan.modeContext = "## CHANGE_DIFF\n\nBase: " + df.Base + "\n\n" + df.DiffText
		plan.include = df.Files
		plan.roots = df.Files
		cfgObj := isolatedConfig(".audit-packs/audit-diff.xml", plan.modeBudget, true, true, df.Files)
		cfgObj.Output.Git = &repomixGit{IncludeLogs: true, IncludeLogsCount: 10}
		plan.packFilePath = ".audit-packs/audit-diff.xml"
		plan.packConfig = &cfgObj
	case ModeSlice:
		plan.modeBudget = b.cfg.PackSliceBudgetTokens
		include, err := normalizeSliceInclude(dir, req.Paths)
		if err != nil {
			return plan, err
		}
		plan.include = include
		for _, p := range req.Paths {
			if p = strings.TrimSpace(p); p != "" {
				plan.roots = append(plan.roots, p)
			}
		}
		cfgObj := isolatedConfig(".audit-packs/audit-slice.xml", plan.modeBudget, true, true, plan.include)
		plan.packFilePath = ".audit-packs/audit-slice.xml"
		plan.packConfig = &cfgObj
	}
	return plan, nil
}

// kernelContextForCombined returns the kernel context text
// for the combined instructions, plus a benchmark evidence
// page in front of it when the checkout carries one (or a
// TBD page the builder writes, per the skill: missing
// metrics are TBD, never invented).
func kernelContextForCombined(kernelCtx, dir, auditDir string) string {
	benchPath := filepath.Join(auditDir, "BENCHMARK_EVIDENCE.md")
	raw, err := os.ReadFile(benchPath)
	if err != nil {
		page := "# Benchmark evidence\n\n- Throughput (tok/s or GB/s): TBD\n- Accuracy vs the FP32 reference: TBD\n- Notes: no benchmark evidence was present in the checkout; every figure here is TBD, never invented.\n"
		_ = os.WriteFile(benchPath, []byte(page), 0o644)
		raw = []byte(page)
	}
	return string(raw) + "\n" + kernelCtx
}

// topLevelRoots reduces a tracked file list to the unique
// top-level entries (a root file stays itself, a directory
// becomes its first segment), for the slicer's FULL_REPO
// roots.
func topLevelRoots(tracked []string) []string {
	set := map[string]bool{}
	for _, path := range tracked {
		first, _, _ := strings.Cut(path, "/")
		if first != "" && first != ".audit-packs" {
			set[first] = true
		}
	}
	out := make([]string, 0, len(set))
	for k := range set {
		out = append(out, k)
	}
	sort.Strings(out)
	return out
}

// runModePack produces the mode pack file set and returns
// the pack file names (checkout-relative basenames inside
// .audit-packs).
func (b *Builder) runModePack(ctx context.Context, dir, auditDir string, req Request, f reconFacts, plan modePlan, m *Manifest) ([]string, error) {
	if req.Mode != ModeFullRepo {
		if err := writeRepomixConfig(filepath.Join(auditDir, "mode.config.json"), *plan.packConfig); err != nil {
			return nil, err
		}
		res, err := b.runRepomix(ctx, dir, "-c", ".audit-packs/mode.config.json")
		if err != nil {
			return nil, toolFailedf("repomix mode pack: %v", err)
		}
		if err := b.checkPackOutput(dir, plan.packFilePath, res, plan.modeBudget); err != nil {
			return nil, err
		}
		return []string{filepath.Base(plan.packFilePath)}, nil
	}

	// FULL_REPO main path: the token-count tree first (best
	// effort; the config rules carry the build either way),
	// then the root config.
	if _, err := b.runRepomix(ctx, dir, "--token-count-tree", "5000"); err != nil {
		b.log.Warn("packbuild", "token_tree_failed", "repomix token-count tree failed; the root config rules carry the pack", "reason", err.Error())
	}
	tracked := b.probe.gitTrackedFiles(ctx, dir)
	rootCfg, notes := fullRepoConfig(b.cfg.PackFullRepoBudgetTokens, f, tracked, dir)
	m.Notes = append(m.Notes, notes...)
	if err := writeRepomixConfig(filepath.Join(dir, "repomix.config.json"), rootCfg); err != nil {
		return nil, err
	}
	// Config priority (the skill's step 1 conflict check):
	// when recon found a root config from the shadowing
	// family, Repomix picking its own config would ignore
	// the JSON just written and govern the pack with the
	// checkout's config instead. Name the conflict on the
	// manifest and run the main pack with an explicit -c so
	// the module's config governs (the isolated modes
	// already run under an explicit -c the same way).
	var res CommandResult
	var err error
	if f.ConfigConflict != "" {
		m.Notes = append(m.Notes, fmt.Sprintf("config priority conflict: %s at the checkout root shadows JSON configs when Repomix picks its config; the main pack ran with an explicit -c repomix.config.json so the module's config governed", f.ConfigConflict))
		res, err = b.runRepomix(ctx, dir, "-c", "repomix.config.json")
	} else {
		res, err = b.runRepomix(ctx, dir)
	}
	if err != nil {
		return nil, toolFailedf("repomix full pack: %v", err)
	}
	total := repomixTotalTokens(combinedText(res))
	if res.ExitCode == 0 && (total < 0 || total <= plan.modeBudget) {
		if err := requirePackFile(dir, ".audit-packs/audit-pack.xml"); err != nil {
			return nil, err
		}
		return []string{"audit-pack.xml"}, nil
	}
	if res.ExitCode != 0 && total < 0 {
		// No readable total and a refusal: the run failed for
		// a reason the budget logic cannot judge (a bad
		// config is the proven case). Fail with the tool's
		// own words instead of mistaking it for overflow.
		return nil, toolFailedf("repomix full pack exited %d with no readable token total: %s", res.ExitCode, tailText(res.Stderr, 300))
	}
	if total >= 0 && total <= plan.modeBudget {
		// Repomix exited non-zero but wrote a pack inside the
		// budget (its security check is the usual cause); the
		// verify stage judges the artifact, and the fact is
		// recorded on the build's log.
		b.log.Warn("packbuild", "repomix_nonzero", "repomix exited non-zero with a pack inside budget; verify judges the artifact", "exit", res.ExitCode, "total_tokens", total)
		if err := requirePackFile(dir, ".audit-packs/audit-pack.xml"); err != nil {
			return nil, err
		}
		return []string{"audit-pack.xml"}, nil
	}
	// Overflow: the isolated skeleton plus subsystem slices.
	b.log.Info("packbuild", "full_repo_overflow", "FULL_REPO pack exceeded its budget; falling back to the skeleton plus subsystem slices", "total_tokens", total)
	m.Notes = append(m.Notes, fmt.Sprintf("FULL_REPO mode pack exceeded its %d token budget; the bundle carries the skeleton plus subsystem slices instead", plan.modeBudget))
	skeleton := skeletonConfig(f, plan.modeBudget)
	if err := writeRepomixConfig(filepath.Join(auditDir, "mode.config.json"), skeleton); err != nil {
		return nil, err
	}
	sres, err := b.runRepomix(ctx, dir, "-c", ".audit-packs/mode.config.json")
	if err != nil {
		return nil, toolFailedf("repomix skeleton pack: %v", err)
	}
	if err := requirePackFile(dir, ".audit-packs/audit-skeleton.xml"); err != nil {
		return nil, fmt.Errorf("packbuild: skeleton pack: %w (repomix said: %s)", err, tailText(sres.Stderr, 300))
	}
	files := []string{"audit-skeleton.xml"}
	for _, sub := range subsystemDirs(f) {
		name := "slice-" + sub + ".xml"
		cfgObj := isolatedConfig(".audit-packs/"+name, b.cfg.PackSliceBudgetTokens, false, true, []string{sub + "/**"})
		cfgName := "subsystem-" + sub + ".config.json"
		if err := writeRepomixConfig(filepath.Join(auditDir, cfgName), cfgObj); err != nil {
			return nil, err
		}
		if _, err := b.runRepomix(ctx, dir, "-c", ".audit-packs/"+cfgName); err != nil {
			return nil, toolFailedf("repomix subsystem slice %s: %v", sub, err)
		}
		if err := requirePackFile(dir, ".audit-packs/"+name); err != nil {
			return nil, err
		}
		files = append(files, name)
	}
	return files, nil
}

// checkPackOutput judges one isolated mode pack run: the
// output file must exist and be non-empty, and a readable
// Repomix total over the mode budget fails the build (the
// skill's mode ceilings are hard).
func (b *Builder) checkPackOutput(dir, relPath string, res CommandResult, budget int) error {
	if err := requirePackFile(dir, relPath); err != nil {
		return fmt.Errorf("packbuild: mode pack: %w (repomix said: %s)", err, tailText(res.Stderr, 300))
	}
	if total := repomixTotalTokens(combinedText(res)); total > budget {
		return toolFailedf("mode pack totals %d tokens, over its %d budget", total, budget)
	}
	if res.ExitCode != 0 {
		b.log.Warn("packbuild", "repomix_nonzero", "repomix exited non-zero with a pack inside budget; verify judges the artifact", "exit", res.ExitCode, "pack", relPath)
	}
	return nil
}

// requirePackFile requires a pack output to exist and be
// non-empty (zero files matched is a failure, per the
// skill's post-pack integrity checks).
func requirePackFile(dir, relPath string) error {
	info, err := os.Stat(filepath.Join(dir, relPath))
	if err != nil {
		return toolFailedf("pack output %s was not written", relPath)
	}
	if info.Size() == 0 {
		return toolFailedf("pack output %s is empty (zero files matched)", relPath)
	}
	return nil
}

// runSlicing runs slice_pack.py over the mode's roots, then
// Repomix once per slice config the slicer wrote, and
// returns the parsed slice manifest.
func (b *Builder) runSlicing(ctx context.Context, dir, auditDir string, req Request, roots []string) (sliceManifestData, error) {
	args := []string{
		b.scriptPath("slice_pack.py"),
		"--budget", fmt.Sprint(req.SliceBudget),
		"--instructions-file", ".audit-packs/COMBINED_INSTRUCTIONS.md",
		"--slim-header-file", ".audit-packs/SLIM_INSTRUCTIONS.md",
		"--out-dir", ".audit-packs",
	}
	args = append(args, roots...)
	res, err := b.runTool(ctx, dir, b.cfg.PackPythonCmd, args...)
	if err != nil {
		return sliceManifestData{}, toolFailedf("slice_pack: %v", err)
	}
	if res.ExitCode != 0 {
		return sliceManifestData{}, toolFailedf("slice_pack exited %d: %s", res.ExitCode, tailText(res.Stderr, 300))
	}
	raw, err := os.ReadFile(filepath.Join(auditDir, "SLICE_MANIFEST.md"))
	if err != nil {
		return sliceManifestData{}, toolFailedf("slice_pack wrote no SLICE_MANIFEST.md: %v", err)
	}
	data := parseSliceManifest(string(raw))
	if len(data.Slices) == 0 {
		return data, toolFailedf("slice_pack produced no slices (no files matched, or every file is oversize: %d oversize)", len(data.Oversize))
	}
	for _, slice := range data.Slices {
		if _, err := b.runRepomix(ctx, dir, "-c", ".audit-packs/"+slice.Config); err != nil {
			return data, toolFailedf("repomix slice %d: %v", slice.Index, err)
		}
		if err := requirePackFile(dir, slice.PackOutput); err != nil {
			return data, err
		}
	}
	return data, nil
}

// runVerify runs verify_pack (integrity only, never
// --calibrate) over the slices and the mode packs, and
// returns the verify record plus the bundle's slice facts
// with verify's own token counts.
func (b *Builder) runVerify(ctx context.Context, dir string, req Request, f reconFacts, plan modePlan, sliceData sliceManifestData, packFiles []string) (VerifyRecord, []SliceFact, error) {
	// Post-pack secret scan first (the skill's post-pack
	// integrity rule: zero leaked credentials). The embedded
	// instructions are already scrubbed, so a hit rode in
	// inside a packed source file; the build refuses to
	// store a bundle carrying credential-shaped text.
	scanPaths := make([]string, 0, len(packFiles)+len(sliceData.Slices))
	for _, name := range packFiles {
		scanPaths = append(scanPaths, ".audit-packs/"+name)
	}
	for _, s := range sliceData.Slices {
		scanPaths = append(scanPaths, s.PackOutput)
	}
	for _, rel := range scanPaths {
		raw, err := os.ReadFile(filepath.Join(dir, rel))
		if err != nil {
			return VerifyRecord{}, nil, toolFailedf("reading pack output %s for the secret scan: %v", rel, err)
		}
		if rec := detectSecrets(string(raw)); rec.Fired {
			return VerifyRecord{}, nil, fmt.Errorf("%w: pack output %s contains credential-shaped text (patterns: %s); refusing to store the bundle", ErrVerifyFailed, rel, strings.Join(rec.Patterns, ", "))
		}
	}
	stamp := f.ShortCommit
	if !f.HasGit {
		stamp = "NO_GIT"
	}
	baseArgs := []string{
		b.scriptPath("verify_pack.py"),
		"--expect-stamp", stamp,
		"--expect", "Critical Invariants",
	}
	var slicePaths []string
	for _, s := range sliceData.Slices {
		slicePaths = append(slicePaths, s.PackOutput)
	}
	sliceOutcome, err := b.runVerifyCall(ctx, dir, req.SliceBudget, baseArgs, slicePaths)
	if err != nil {
		return VerifyRecord{}, nil, err
	}
	rec := VerifyRecord{SliceVerdict: sliceOutcome.Verdict, Counting: sliceOutcome.Counting}
	if sliceOutcome.Verdict != "PASS" {
		return rec, nil, fmt.Errorf("%w: slices: %s", ErrVerifyFailed, verifyFailureDetail(sliceOutcome))
	}
	// Slice 1 additionally proves the full instructions are
	// embedded, sampled line by line by the script.
	firstArgs := append(append([]string{}, baseArgs...), "--instructions-file", ".audit-packs/COMBINED_INSTRUCTIONS.md")
	firstOutcome, err := b.runVerifyCall(ctx, dir, req.SliceBudget, firstArgs, slicePaths[:1])
	if err != nil {
		return rec, nil, err
	}
	if firstOutcome.Verdict != "PASS" {
		return rec, nil, fmt.Errorf("%w: slice 1 instructions embedding: %s", ErrVerifyFailed, verifyFailureDetail(firstOutcome))
	}
	// The mode packs verify at the mode budget.
	packPaths := make([]string, 0, len(packFiles))
	for _, name := range packFiles {
		packPaths = append(packPaths, ".audit-packs/"+name)
	}
	modeOutcome, err := b.runVerifyCall(ctx, dir, plan.modeBudget, baseArgs, packPaths)
	if err != nil {
		return rec, nil, err
	}
	rec.ModePackVerdict = modeOutcome.Verdict
	if modeOutcome.Verdict != "PASS" {
		return rec, nil, fmt.Errorf("%w: mode packs: %s", ErrVerifyFailed, verifyFailureDetail(modeOutcome))
	}
	// Slice facts carry verify's token counts.
	byBase := map[string]verifyFileFact{}
	for _, vf := range sliceOutcome.Files {
		byBase[filepath.Base(vf.Path)] = vf
	}
	var slices []SliceFact
	for _, s := range sliceData.Slices {
		fact := SliceFact{Index: s.Index, File: filepath.Base(s.PackOutput), Files: s.Files, Header: s.Header}
		if vf, ok := byBase[fact.File]; ok {
			fact.Tokens = vf.Tokens
		}
		slices = append(slices, fact)
	}
	return rec, slices, nil
}

// runVerifyCall runs one verify_pack invocation at one
// budget over the named packs and parses its output. A
// non-zero exit is the tool's FAIL or ERROR verdict, read
// from its own output, not an error here; an unreadable
// verdict IS an error.
func (b *Builder) runVerifyCall(ctx context.Context, dir string, budget int, baseArgs, packs []string) (verifyOutcome, error) {
	args := append(append([]string{}, baseArgs...), "--budget", fmt.Sprint(budget))
	args = append(args, packs...)
	res, err := b.runTool(ctx, dir, b.cfg.PackPythonCmd, args...)
	if err != nil {
		return verifyOutcome{}, toolFailedf("verify_pack: %v", err)
	}
	outcome := parseVerifyOutput(combinedText(res))
	if outcome.Verdict == "" {
		return outcome, toolFailedf("verify_pack printed no verdict (exit %d): %s", res.ExitCode, tailText(res.Stderr, 300))
	}
	return outcome, nil
}

// verifyFailureDetail names the packs that failed a verify
// run, for the refusal message.
func verifyFailureDetail(o verifyOutcome) string {
	var failed []string
	for _, f := range o.Files {
		if !f.Passed {
			failed = append(failed, fmt.Sprintf("%s (%d tokens)", filepath.Base(f.Path), f.Tokens))
		}
	}
	if len(failed) == 0 {
		return "verdict " + o.Verdict
	}
	return "verdict " + o.Verdict + "; failed: " + strings.Join(failed, ", ")
}

// collectBundleFiles reads the finished bundle's files out
// of the checkout's pack area: the slices, the slice
// manifest, the mode packs, the slim header when the slicer
// wrote one, and the kernel context in KERNEL mode. The
// combined instructions and the truth are added by the
// caller from memory (their scrubbed, final text).
func collectBundleFiles(dir, auditDir string, packFiles []string, sliceData sliceManifestData) (map[string][]byte, error) {
	files := map[string][]byte{}
	add := func(name string) error {
		raw, err := os.ReadFile(filepath.Join(auditDir, name))
		if err != nil {
			return fmt.Errorf("packbuild: reading bundle file %s: %w", name, err)
		}
		files[name] = raw
		return nil
	}
	for _, s := range sliceData.Slices {
		if err := add(filepath.Base(s.PackOutput)); err != nil {
			return nil, err
		}
	}
	for _, name := range packFiles {
		if err := add(name); err != nil {
			return nil, err
		}
	}
	if err := add("SLICE_MANIFEST.md"); err != nil {
		return nil, err
	}
	if _, err := os.Stat(filepath.Join(auditDir, "SLIM_INSTRUCTIONS.md")); err == nil {
		if err := add("SLIM_INSTRUCTIONS.md"); err != nil {
			return nil, err
		}
	}
	if _, err := os.Stat(filepath.Join(auditDir, "KERNEL_CONTEXT.md")); err == nil {
		if err := add("KERNEL_CONTEXT.md"); err != nil {
			return nil, err
		}
	}
	return files, nil
}
