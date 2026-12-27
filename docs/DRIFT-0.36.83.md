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

GATE_COUNTS_PENDING

## Server release build

BUILD_PENDING

## Emulator proof

PROOF_PENDING

Parked as a draft for the coordinator. No ready, no
merge, no publish.
