# DRIFT 0.36.140: Linux environment part A, the environment core

Part A of the five-release Linux environment series cut by
docs/campaign/study-linux-environment-backend-2026-12-30.md.
The series runs 0.36.140 (A) to 0.36.144 (E); the study note's
numbering stands as written.

## What landed

A new crate, core/38-linux-env (pa-linux-env), ports the
original AndroidHarness environment manager: the app downloads
the Termux repository's Debian index (always from Termux's own
hosts), resolves the dependency closure in its own code,
downloads the individual .deb files SHA-256-verified against
the index (pool files may come from mirrors ranked by a live
latency probe; the mirror list lives in named config), and
extracts them itself into filesDir/linux. No proot, no
bootstrap archive, no second app.

The three extraction repairs are in: absolute Termux symlinks
rewritten relative; Termux shebangs rewritten to the deployed
prefix with the Android-bridge wrappers (pm, am, cmd and the
termux-am shims) dropped so they stop shadowing /system; git's
embedded SHELL_PATH string patched in the ELF in place.

State and trust: a marker file (.alpha83-installed) plus
per-package file records under .alpha83-env/records/; the
marker is never trusted alone, and a package whose proof
binaries vanished reads as broken, not installed. App start
self-heals: relinks, re-patches, rewrites, and reinstalls
packages whose proof files are gone.

Named config carries the package sets (linux_env_core_packages
= bash,busybox,ca-certificates,termux-exec,git; the full set
adds gh,python,python-pip,nodejs,npm through
linux_env_full_packages), the official and mirror host lists,
and the feature switch linux_env_enabled.

Four doors into the one install routine: the first-run
Power-ups row, the Settings screen (Integrations, "Terminal &
environment"), the chat details sheet row, and the in-run
EnvironmentRequest card raised when a shell tool answers
environment-not-ready. The in-run door stops at raising the
request and handing control to the install routine, per the
series cut: the approval ask class is part C and the execution
road is part B.

Tools: pkg_search and pkg_list answer from the real index and
the real marker; env_status reports the real prefix state
including its true size on disk. pkg_install stays behind the
existing template seam answering as it did before; wiring it
to this backend is part B's job, stated plainly.

## Proof-found fixes inside this release

Two defects were found by the emulator proof and fixed in
this release, each with its own commit and test:

1. The CA bundle. The live Termux ca-certificates package
   ships the bundle as etc/tls/cert.pem only. The proof entry
   (and the TLS environment variables) name etc/tls/cacert.pem,
   which the original app materialized from a Mozilla bundle
   shipped as an APK asset. A clean core install therefore
   read Broken on ca-certificates. The install now copies the
   package's own cert.pem to cacert.pem (mode 644) and records
   the copy on the package's file record, so the records stay
   truthful and the bytes still come from the repository.
   Divergence from the original: no APK asset; the bundle
   source is the package itself.

2. The progress wording showed the word "null" during the
   resolving phase (org.json words a JSON null as the text
   "null", and there is no current package yet). The wording
   now treats that text as no package.

## Decisions and divergences

- Start repair heals proof-broken packages only. The
  original also finishes missing full-set packages at start
  because its first run always installs the full set; this
  build's doors offer a core-only install, so a start-time
  heal must not silently download the rest of the full set.
  Finishing a set is the doors' and update()'s job.
  Recorded-file-only breakage (proof intact) is repaired on
  ask, never at start, matching the original's
  checkRecordedFiles=false at start.
- The env request card installs the core set, the honest
  minimum a blocked run needs; the full set stays a
  Settings-screen choice.
- Hardlinks extract as a real hard link, falling back to a
  copy, falling back to missing (which the records then call
  broken and a reinstall heals); deliberately better than the
  original's empty file.
- bzip2-compressed data.tar returns a plain
  unsupported-format error. No Termux package uses it.
- Special tar entries (devices, fifos) are skipped rather
  than written as empty files, and stay out of the returned
  installed-path list.
- The shell tools build a per-call manager from the handed-in
  config, so the tool seam's index cache lives one call; the
  doors share the process-wide manager in app-core. A shared
  manager behind the tool seam is part B's wiring concern.
- The deployed-copy staging machinery and the
  removal-protection layer from the original were not ported
  (study section 8). NG29's GitHub auth files still land
  under files/toolchain, not files/linux; the prefix
  reconciliation is part B's inheritance.

## What part B inherits

- The manager itself: install, update, repair, status,
  search, and the cached index, behind the doors and the
  JNI exports in app-core/src/linux_env_jni.rs.
- The marker and the per-package file records, including the
  materialized cacert.pem on ca-certificates' record.
- The environment map (process_env in envmap.rs), built and
  tested here, consumed by nothing yet: B wires it into the
  shell and git tools.
- The pending-request static and its raise site in
  shell_jni.rs, plus LinuxEnvCardPolicy on the Java side.
- The deployed prefix path: extracted shebangs already point
  at {tmp_root}/{package}/linux; the deployed copies
  themselves are B's road, as is the linker-shim runner.
- The downloads dir (files_root/pkg-debs) and the staged
  download machinery with checksum failover.
- The NG29 prefix reconciliation (files/toolchain versus
  files/linux).
- pkg_install's seam: B wires it to this backend and gives
  it the install progress value the study specifies.

## Measured on the emulator proof

Core set through the first-run door on a fresh AVD
(harness140): 55 packages installed (the five named core
packages plus their closure), 90,170,127 bytes in 4,228
files on disk. Captures and the full readout are in
app-captures/captures-0.36.140/.
