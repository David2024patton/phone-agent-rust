# DRIFT 0.36.142: Linux environment part B, the execution road

Part A (0.36.140) provisioned the environment and never
ran a command. This release builds the road the study
specified: commands execute inside the environment, and
pkg_install runs the core's real backend. One defect in
part A's own work surfaced the moment the road was
driven, and is fixed here. One wall on the proof
emulator is recorded below with its evidence; it is an
emulator artifact, and the on-device payload proof is
owed on real ARM hardware.

## What landed

- The road core in core/38-linux-env:
  - shims.rs: the shim file (etc/alpha83-shims.sh), a
    port of the original's ShellShims. ELF entries are
    shell functions that launch the entry through the
    dynamic linker; scripts dispatch to node, python,
    or bash by shebang; the entry path is never
    canonicalized, so a tool that dispatches on
    argv[0] keeps working. Freshness is the generated
    header line; the scan covers bin and bin/applets.
  - exec.rs: the invocation. When the prefix bash
    exists, a command runs as linker + prefix bash
    -c (shim prelude + command) with the full env map;
    with no linker on the device it runs the prefix
    bash directly. env_ready is the same proof file
    the status check uses.
  - deploy.rs: the deployed-copy staging for the
    shell tier. The tarball carries the prefix minus
    the auth files (home/.gh-token,
    home/.config/gh/hosts.yml, etc/gitconfig never
    ride it); freshness is the installed-set hash
    plus the tarball content hash in the marker; the
    deploy script is one chain whose tag write is
    inside the chain, so a failed deploy never stamps
    itself current. The deployed gitconfig is the
    plain body only, by design.
  - shared.rs: one process-wide manager, keyed by
    config equality, behind every seam. Part A left
    the shell tools building a manager per call; the
    JNI shared_manager now delegates to the same cell.
- pkg_install behind the core/31-tools-shell seam:
  the real backend in the original's order. Readiness
  first (missing core packages answer the plain
  not-ready sentence and raise the EnvironmentRequest
  through the shell JNI), then missing names, then
  invalid names, then the core install with the
  progress sink wired, then the after-proof: every
  requested name in the marker, none of them broken.
  The progress value (phase, current package,
  completed list, byte counts) rides a tool-context
  sink (progress.rs, a serde-skipped field on the
  shell tools config) into the same progress cell
  LinuxEnv.progressLine() reads; MainActivity polls
  it every 600 ms while a run is active and shows
  "Installing packages: ..." on the run state line.
  The template road still answers when no
  environment is configured, as before.
- The runners take the road: the shell ProcessRunner
  and the background job store, the git tools'
  ProcessRunner, and the workspace Bash all build
  the core's invocation when the environment is
  enabled and ready, and keep the legacy shell
  otherwise. The workspace Bash builds the
  invocation after its escape scan reads the model's
  command text, so the prefix paths in the prelude
  cannot trip the scan; its process-group and cancel
  machinery are unchanged.
- NG29 prefix reconciliation: the provisioning
  prefix default moved from files/toolchain to
  files/linux (a stored "toolchain" upgrades on
  load; a user-named folder stands). After
  reconciliation the provisioned gitconfig and the
  environment's gitconfig are the same file, so
  envmap's ensure_gitconfig is seed-only now: it
  writes the plain body when the file is missing or
  empty and never rewrites a provisioned body (the
  token insteadOf rewrite survives). A successful
  provision sweeps the stale token file and gh
  hosts file out of files/toolchain: files only,
  best effort, values never read, and never when
  the user named their own prefix.
- The abi fix (below): LinuxEnvConfig::current_abi
  reads the device ABI.

## The abi defect, and the fix

Part A's current_abi() returned the architecture the
app library was compiled for (std::env::consts::ARCH,
aarch64). The original's abiName reads the device's
own ABI (Build.SUPPORTED_ABIS[0]). On a native device
the two agree. On the x86_64 proof emulator the app
runs its ARM build under translation, so part A
provisioned an AARCH64 prefix, and part A's proofs
passed because they checked file presence, never
execution. The first Bash call down the new road
failed with the linker naming it exactly:
".../bin/bash is for EM_AARCH64 (183) instead of
EM_X86_64 (62)".

The fix reads ro.product.cpu.abi (the property
SUPPORTED_ABIS[0] reports) and maps it to the Termux
name (arm64-v8a to aarch64, x86_64 to x86_64,
armeabi-v7a to arm, x86 to i686), with the build
architecture as the fallback off Android. After the
fix the proof prefix re-provisioned to X86-64
(readelf-verified on bash and git).

One consequence left standing, named here rather
than papered over: the environment's proof check is
presence-based (part A's BINARY_PROOF), so a prefix
installed under a wrong abi pick reports Ready with
binaries the device cannot run. The only installs
that can hold a wrong-arch prefix are translated or
cross-arch ones (a native device's old and new picks
agree). The cure is a reinstall; making the marker
record the abi and the status proof check it is a
hardening part C or later can take.

## The translated-exec wall on the x86_64 emulator

With the architecture right, the in-app Bash payload
still does not run on the x86_64 proof emulator:
CANNOT LINK EXECUTABLE ".../files/linux/bin/bash":
library "libandroid-support.so" not found. The
library is in files/linux/lib and LD_LIBRARY_PATH
names that directory, in the same env map the
original builds. The identical invocation, run by
hand as the app uid (u0_a194) outside the app
process, prints "hello-from-bash" and "git version
2.98.0". The app process on this emulator runs under
ARM translation (libndk_translation.so is present in
its maps), and a translated process's exec of the
native linker loses the app-data library path; the
failure record names the prefix bash as the executed
program, so the road up to the exec is proven, and
the launch shape (linker + prefix bash, shim
prelude, the full env map) is the original's own,
read line by line from its shellProcessBuilder and
InteractiveTerminalManager. A native ARM AVD cannot
settle it on this host: the emulator refuses the
image ("Avd's CPU Architecture 'arm64' is not
supported by the QEMU2 emulator on x86_64 host").
The payload proof (git --version and a real git
operation and a script run, inside the app) is
therefore owed on real ARM hardware, with the
finisher's build or David's shake-down. It is the
one proof leg this release does not close.

## Decisions and divergences

- The deployed copy's last mile is NOT driven in
  this release. deploy.rs builds and unit-tests the
  staging, the freshness rule, and both scripts,
  but no production flow runs the deploy script:
  the bridge command that carries it, and the
  shell-tier auth sync (the deployed gitconfig
  carrying the token rewrite), belong to part C's
  approval surface work, where the study puts the
  shell tier's remaining decisions. The app-uid
  tier is the road this release ships.
- The helper name toolchain_prefix in the
  provisioning JNI predates the reconciliation and
  stays; it names the default folder the sweep
  cleans, which is still files/toolchain.
- env_status, pkg_search, and pkg_list ride the
  shared manager unchanged in behavior; their
  per-call managers are gone.

## What part C inherits

- The PackageInstall ask class in core/12-approvals
  (non-waivable, per the study) and the
  pending-approval notification as a general
  surface. pkg_install today rides the ordinary
  ladder like every world-acting tool.
- The deployed-copy bridge execution: run
  deploy_script through the bridge when the set
  hash moves, refresh on the core's own freshness
  rule, and the shell-tier auth sync into the
  deployed etc/gitconfig.
- Optional hardening: record the abi in the
  installed marker and check it in the status
  proof, so a wrong-arch prefix reads broken and
  self-heals instead of Ready.

## Proof

Gates on ubuntu-server (final tree): cargo test
--workspace 2,842 passed / 0 failed / 2 ignored,
clippy and fmt exit 0, javac 642 classes, all 13
standalone Java suites green.

Emulator proof in app-captures/captures-0.36.142/
with evidence.txt: pkg_install installing jq in a
live run (approval card, executed card, marker and
binary verified); the PDF-job shape (search, plan
file, shell call) at 5/5 steps with plan.md read
back from disk; the not-provisioned pkg_install
answer and the EnvironmentRequest card on a fresh
AVD; the abi defect's two failure records and the
hand-run invocation printing git 2.98.0 as the app
uid. The in-app payload execution on real ARM
hardware is the owed leg, per the section above.
