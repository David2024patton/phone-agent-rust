# DRIFT 0.36.83: the file transfer tool families (KG23)

## What shipped

Parity item KG23: the original's file transfer
families, FTP and SFTP sync, an FTP server, and
remote workspaces. The local workspace read, write,
edit, copy, and move shapes were already landed in
core/25-tools-workspace; this release builds only
the transfer remainder and duplicates none of them.

The family, in core/30-tools-transfer (new crate
pa-tools-transfer, one module per job):

- paths.rs: the original's TransferPaths rules.
  Relative paths carry no absolute root, backslash,
  control character, empty, dot, or dot-dot segment;
  the FTP resolver folds a client path against the
  session folder and refuses to climb above the
  root; the skip rule drops .git, .gradle,
  node_modules, build, and .idea segments and the
  transfer temporary prefixes.
- files.rs: the TransferFiles contract (stat, list,
  read, mkdir, writeAtomic) and LocalTransferFiles
  over the workspace root. Only ordinary files below
  the root are served: symbolic link steps and
  special files are refused, listings hide temporary
  names, and a write stages through a temporary file
  in the same folder, runs the caller's
  before-commit check, and publishes by rename.
  hash_of is the original's SHA-256 file hash.
- sync.rs: the SyncEngine port. Preview walks the
  source, hashes every file, and plans copies against
  the target hash with directories and an unchanged
  count. Apply creates the planned folders, skips
  replacements unless replace is set, rechecks the
  destination hash immediately before publishing,
  and verifies the source digest inside the atomic
  write. Nothing is ever deleted. Limits are the
  original's: 512 MB per file, 1 GB total, 10,000
  entries, depth 32.
- profile.rs: the SyncProfile port (FTP or SFTP,
  host, port, username, password, remote folder,
  fingerprint, private key, passphrase) with the
  original's validation, the SHA256: host key pin
  rule for SFTP, and the 30 profile cap named. A
  profile's Debug never prints a secret.
- ftp_client.rs: a passive FTP client over std TCP,
  the FtpTransferFiles port: EPSV first with a PASV
  fallback, binary type, MLST with a listing
  fallback, and publish by storing to a temporary
  remote name and renaming it over the target.
- ftp_server.rs: the FtpShareServer port. Passive
  mode only; no anonymous login, no active data
  connections, no shell commands, no symbolic links.
  Login takes three attempts per session, the client
  count is capped (4 by default), writes run only
  when the share is not read only and stage
  atomically through LocalTransferFiles, and the
  bind is loopback unless the local network is asked
  for, which then accepts only loopback and private
  addresses. Commands: USER, PASS, FEAT, SYST, OPTS,
  NOOP, PWD, TYPE, CWD, CDUP, EPSV, PASV, LIST, NLST,
  MLSD, MLST, SIZE, MDTM, RETR, STOR, MKD, DELE, RMD,
  RNFR, RNTO, QUIT.
- remote.rs: the remote workspace in the original's
  SshFs shape over a transport seam (RemoteBackend):
  a saved SSH profile with a pinned host key, path
  containment under the remote root, the 32 MiB read
  cap with the original's use-the-terminal sentence,
  and a write staged to a temporary name and
  published by rename, with the temp removed on
  failure. RemoteSyncFiles adapts the workspace to
  the sync contract.

Nine agent tools ride the family: transfer_sync_preview
(read only), transfer_sync_apply (world acting),
transfer_share_start (world acting),
transfer_share_status (read only), transfer_share_stop
(world acting), remote_stat, remote_list, remote_read
(read only), and remote_write (world acting). The
world acting tools carry the world acting class, so
they ride the existing approvals ladder and the
BLOCKED floor exactly like the other workspace
tools; no second gate was built.

Settings (core/01-config, all named, nothing hard
coded): tools_transfer_enabled (default on),
transfer_family_token_estimate (1350), one switch per
tool (read only ships on, world acting ships off),
transfer_max_file_bytes (512 MB),
transfer_max_total_bytes (1 GB), transfer_max_entries
(10,000), transfer_max_depth (32), transfer_share_port
(2121), transfer_share_username and
transfer_share_password (empty until set; never
printed to a log, pulse, or tool result),
transfer_share_read_only (on), transfer_share_lan
(off), transfer_share_max_clients (4),
transfer_connect_timeout_ms (15,000),
transfer_remote_read_max_bytes (32 MiB),
transfer_sync_profile_json (empty until a connection
is saved; never printed), and
transfer_sftp_backend_ready (false, see the honest
gap below).

Wiring: app-core transfer_jni.rs (the settings to
config mapping, the per-run TransferRegistry, and the
nativeTransferToolsJson, nativeTransferSettingsJson,
and nativeSaveTransferSettings exports; the settings
export omits the share password and the sync profile
entirely), the agent_jni MultiRegistry family (begin
flag, resume family, and Pal begin shape rows), the
15-pals known family transfer_tools, and the shell:
Core.java natives, the AgentRunner transfer family
(keyword and Pal selection, Pal restriction, resume
reinstatement, offered tools), and a Transfer tools
section on the Tools screen (master switch, one
switch per tool, and a footer stating the limits in
plain words, including that FTP sends passwords and
files unencrypted).

Debugging, linting, and telemetry are in from birth:
every outcome carries diag lines with event names and
proof words only (never a path, host, credential, or
file content), and diag.rs names the Beacon pulse
events for the family (transfer_tools.tool_finished,
tool_refused, sync_copied, share_started,
share_stopped, sftp_unavailable).

## Honest gaps

- SFTP is not provisioned in this build. No SSH
  library is bundled, so the production RemoteBackend
  is the not-provisioned backend: SFTP sync and the
  four remote workspace tools answer with the plain
  sentence "SFTP is not provisioned in this build
  yet. FTP sync and FTP sharing work today; an SFTP
  remote needs the SSH backend, which is not
  bundled." The transfer_sftp_backend_ready setting
  names the state. The seam, the profile validation
  and host key pin rule, the containment, the read
  cap, and the staged write are proven on the host
  with a fake backend; no SFTP capability is claimed
  beyond that. FTP sync and the FTP share server are
  real std network code and are proven end to end.
- The original stores sync profiles in its encrypted
  preferences and edits them on a Connections
  settings screen. Ours carries the one saved profile
  as the transfer_sync_profile_json named setting and
  the share credentials as named settings; a
  dedicated Connections editor screen is not built in
  this release. The settings sheet export never
  carries a credential or profile value.
- Sharper, found by the emulator proof: no working
  editor for the share password was found in this
  build. The Settings rows "FTP server" and
  "FTP / SFTP sync" are still the old pointer pages
  ("not in the plan yet"), the agent settings tool
  refuses credential keys by design, and the Tools
  screen saves switches only. The non-secret
  username is settable through the agent (proven on
  the emulator); the password is not, so
  transfer_share_start refuses until an editor
  lands. The NG31 custom settings sections were
  also tried on the emulator: a section created in
  the proof session could not be found in the
  Settings list afterward, so that route is
  unverified, not disproven. Closing this needs
  one small follow-up: a real FTP server settings
  page (username, password, port, read only, LAN)
  writing through its own user-only save path, and
  the two stale pointer rows pointed at it. The
  refusal sentence in the tool names "Settings,
  Connections, FTP server"; that page name is the
  follow-up's to build.
- The original's FTP share runs in a foreground
  service with a Stop action in its notification.
  Ours runs the server in the app process behind the
  tool family; the notification service shape is not
  built in this release.
- The original's SSH workspace also routes remote
  shell commands and background jobs (SshJobs) to the
  host. Ours builds the file side of the remote
  workspace only; remote command routing rides the
  shell family and is not claimed here.

## Gates

Local gates on this VM, run by the build lane and
recorded in the landing note: cargo test --workspace
exit 0, 1,726 passed, 0 failed, 112 suites (log
scratch/test-0.36.83.log). cargo clippy --workspace
--all-targets exit 0; the two warnings in the new
crate were fixed and rechecked, remaining warnings
are pre-existing in other crates. cargo fmt --check
exit 0. Full-tree javac exit 0, 394 classes (log
scratch/javac-0.36.83.log, read directly).

## Server release build

Server release build on ubuntu-server in a fresh
private tree (build-0.36.83-tree, sha256 manifest
1,090 files verified identical to the local
worktree), serialized under the gate discipline:
the queue waiter held from 11:43 UTC while 10 to 13
other lane scripts ran, was killed by a server
reboot at about 21:20 UTC, was relaunched, and
started the build at 23:14 UTC when the count
drained to 1. Build exit 0 (CARGO_BUILD_JOBS=2).

APK: phone-agent.apk, 142,399,824 bytes (cap
146,800,640), sha256 2a45d03b13347cd7 (full digest
2a45d03b13347cd7a76536743b25556e84e4aaed4ed647e1f24246dc53eeda49).
Signer SHA-256 digest
175b186342955d25f3c7ca77066eec911ab4bc260a2b5b8438f8bd45ec85cb7d,
unchanged. aapt: versionCode
126, versionName 0.36.83. Eight native libraries,
all arm64-v8a (libphoneagent, libllama,
libllama-common, libggml, libggml-base, libggml-cpu,
libmtmd, libpa_chat_templates); readelf sweep
clean, every library ELF64, DYN, AArch64. Strings
sweep over the whole APK: zero hits for
AndroidHarness and zero hits for Sanuu7.

## Emulator proof

Emulator proof on AVD harness83, adb port 6094
(cloned from harness51 into emu83 on the server;
port verified free first). dumpsys after install:
versionCode 126, versionName 0.36.83. Captures
83-1 to 83-13 in the server build tree under
app-captures/captures/.

Proven live on the emulator:

- The Tools screen Transfer section renders with
  the master switch on and the plain words footer
  (captures 83-3, 83-4). The per-tool switches show
  the shipped defaults exactly: the five read only
  tools on, the four world acting tools off
  (capture 83-10, after two were turned on for the
  drive below).
- transfer_share_status ran through a real agent
  run (Code chat, kilo-auto/free) and the agent
  reported the tool's own answer: "FTP sharing is
  not running." (capture 83-9). The family is
  offered in Code chats; an Assistant chat run did
  not offer it.
- The approvals ladder fired in chat for the world
  acting app_settings_change tool (capture 83-11)
  and for transfer_share_start itself (capture
  83-12): "Run transfer_share_start?
  (transfer_tools). This acts in the world..."
  Allow once carried it out.
- The agent set transfer_share_username to proof83
  through the settings tool, and the settings tool
  refused the password in plain words:
  transfer_share_password "can only be set by the
  user, never by the agent". The secret guard
  works as designed.
- transfer_share_start executed after approval and
  ended in Error without starting a server, because
  the share password is unset (capture 83-13).

PHONE-PROOF remainder, the live share and sync
legs, with the exact end-test steps:

1. Set the FTP share password as the user (see the
   credential editor gap below; on a build with an
   editor, Settings, Connections, FTP server).
   The username proof83 is already set on the proof
   device; set both on a fresh device.
2. In the Tools screen, turn on Start FTP sharing
   and Stop FTP sharing (Transfer tools section).
3. Put a fixture file in the App workspace (the
   workspace write tool, or the Terminal).
4. In a Code chat, ask: "Use transfer_share_start
   to start FTP sharing." Tap Allow once.
5. Ask: "Use transfer_share_status." It must say
   sharing is running on port 2121.
6. From a computer on the same network (or over
   adb forward tcp:2121), connect an FTP client to
   the phone on port 2121, log in with the share
   username and password, list the folder, and
   download the fixture file. The bytes must match
   the workspace file exactly.
7. Upload a second fixture with the client (share
   read only must be off for this), then read it
   back in the workspace.
8. Ask the agent to run transfer_share_stop, then
   transfer_share_status again: not running, and
   the client can no longer connect.
9. Sync leg: save an FTP profile for a reachable
   FTP server, run transfer_sync_preview and
   confirm the plan names the fixture files, then
   turn on Apply a file sync and run
   transfer_sync_apply; the files land on the
   server side and nothing on either side is
   deleted.

Parked as a draft for the coordinator. No ready, no
merge, no publish.
