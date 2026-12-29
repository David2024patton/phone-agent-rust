# Critic tools image

TODO T-H.22, wave 2a. This directory defines the runner tools
image for the Cortex Critic Workbench: a Debian toolbox carrying
the runnable open source tools from CodeRabbit's published tool
catalog (docs.coderabbit.ai/tools/list, read 2026-11-09), each
pinned to one exact version.

## Why this image exists

The workbench server image is Alpine and deliberately minimal,
and the runner executes its per language check packs inside the
workbench process with a scrubbed PATH of
/usr/local/bin:/usr/bin:/bin. A pack can only run a tool its child
process can find, so the tools need a home of their own. This
image is that home. The wiring is live: deploy/docker-compose.yml
builds the workbench image with RUNTIME_BASE defaulting to
deploy-critic-tools:local, and the root Dockerfile's runtime
stage is FROM that base, so the workbench process (and with it
the runner and its scrubbed PATH) runs inside this image and
finds every tool in it. The same image also serves the
vuln-db-sync one-shot service that refreshes the threat
database volume. (Corrected in Lane 11: this README previously
described the wiring as a future wave; it landed before
release 1.20.0.)

Files:

- `Dockerfile` builds the image, tagged by convention
  `deploy-critic-tools:local`, the same local tag shape the
  critics-llama sidecar uses.
- `verify-tools.sh` proves a built image (see below).
- `CHECKSUMS.md` records the sha256 of every downloaded
  artifact and the distro versions of the apt tools, measured
  from the built deploy-critic-tools:local image on 2026-11-29
  (verify-tools.sh: 48 OK, 0 MISSING, 15 EXCLUDED), including
  the T-I.18 / T-I.19 wave. The Dockerfile pins every version
  and downloads only over HTTPS from each project's official
  release location; the recorded checksums are the standing
  proof of what the image carries.

## What is installed

Grouped by install method, exactly as the Dockerfile lays them
out. 41 of the catalog's 56 named tools are installed.

### Release binaries from GitHub releases (18)

- OpenGrep (pattern and security scanning, single manylinux
  binary), ast-grep (structural search and lint), OSV-Scanner
  (package vulnerability scanning).
- Betterleaks (secret scanning; the Gitleaks author's successor,
  chosen over the now feature frozen Gitleaks, which stays the
  named fallback if Betterleaks ever drops its standalone Linux
  binary) and TruffleHog (secret scanning with live credential
  verification upstream).
- golangci-lint (Go), ShellCheck (shell scripts), Dotenv Linter
  (.env files; a Rust binary, which is why it is here and not in
  the pip group), Regal (Rego policies), Squawk (Postgres
  migrations), Buf (Protobuf), oasdiff (OpenAPI diffs), Vale
  (prose).
- Trivy (infrastructure and dependency scanning), TFLint
  (Terraform), Hadolint (Dockerfiles), actionlint (GitHub
  Actions workflows), checkmake (Makefiles).

### Go install tools (4, TODO T-I.19)

govulncheck (reachable Go CVEs), NilAway (nil panic flow
analysis), gosec (Go security checks), and deadcode
(unreachable functions): the Go Precheck Toolpack v2, a spec
addition beyond the CodeRabbit catalog. Three pin exact
versions in Dockerfile ARGs. NilAway publishes no version
tags, so it installs at `@latest` and its pin lands at build
time in CHECKSUMS.md, the same rule as the catalog's
latest-pinned-at-image-build entries. The runner adds three
module hygiene steps beside them (go mod verify, go mod
tidy -diff, go fix -diff) that ride the Go toolchain itself
and need no install.

### apt packages from Debian (3)

Clang-Tidy, Cppcheck, and Verilator are small, well kept Debian
packages, so they ride apt. Their versions are pinned by the
Debian release named in the Dockerfile's FROM line rather than
by per tool arguments; that is the honest pin for distro
packages.

### npm packages (10)

ESLint, Biome (@biomejs/biome), Oxlint, Stylelint,
markdownlint-cli (the command line face of the catalog's
markdownlint entry; its binary is named markdownlint), HTMLHint,
ember-template-lint, React Doctor, Prisma Lint, and smarty-lint
(the modix JavaScript implementation CodeRabbit links to, not
the older PHP program of the same name). React Doctor and Prisma
Lint are pinned at the exact versions CodeRabbit's own tool
pages name, 0.9.18 and 0.13.1, because both are young tools whose
rules still move between releases. Node itself arrives as a
pinned tarball from nodejs.org so the group has a runtime.

### pip packages in a venv at /opt/tools-venv (9 commands, plus 1 library)

Semgrep, Ruff, Pylint, Flake8, SQLFluff, YAMLlint, Checkov,
zizmor, and Blinter, each pinned, each with its console script
linked into /usr/local/bin. Semgrep and zizmor sit in this group
because PyPI is their real distribution route: neither ships a
standalone Linux release binary as its primary artifact. Checkov
is heavy and is included anyway, because pip is its real route
and the catalog lists it.

Microsoft Presidio Analyzer is the plus one: it is a library,
not a command. The package is installed in the venv so the
execution wave can ship a small runner wrapper command that
calls it; in this wave there is deliberately no command to run,
and the verify script proves the package by importing it.

## What is excluded, and why (15)

Every catalog tool not installed above is named here. None is a
silent omission; each waits on a toolchain layer this image does
not carry.

- Clippy: a component of the Rust toolchain, not a standalone
  program. It rides the Rust pack environment that already runs
  cargo check.
- PHPStan, PHPMD, PHPCS: all need a PHP runtime. A PHP layer is
  a later wave if PHP repos ever route here.
- PMD, detekt: both run on the JVM. A JVM layer is a later wave,
  same shape as PHP.
- SwiftLint: built with and for the Swift toolchain, with no
  sensible standalone Linux binary to pin.
- Infer: a heavy platform build (OCaml plus per language front
  ends), not a release binary.
- Luacheck: distributed through LuaRocks and needs a Lua
  runtime.
- RuboCop, Brakeman, Shopify Theme Check: Ruby gems, all three,
  waiting on a Ruby layer that is a later wave.
- Fortitude (Fortran): distributed as a cargo install, so it
  needs the Rust toolchain, the same reason as Clippy.
- LanguageTool: a JVM server jar, heavy and service shaped, the
  opposite of a toolbox binary. Vale covers prose linting here.
- PSScriptAnalyzer: a PowerShell module needing the pwsh
  runtime, another toolchain layer this image does not carry.

## Threat database cache (TODO T-I.18)

`sync-vuln-db.sh` refreshes the shared vulnerability
database cache the scanners and the runner read:

- `known_exploited_vulnerabilities.json`: CISA's Known
  Exploited Vulnerabilities catalog. The runner escalates
  any scanner finding whose CVE is listed to critical and
  badges it `[CISA KEV: Actively Exploited]`.
- `trivy/`: Trivy's vulnerability and Java databases in
  trivy's cache layout. The runner points trivy at it with
  `--cache-dir` and `--skip-db-update` when it is present.
- `osv/`: the OSV offline database (the full archive,
  several GB).
- `ghsa/`: the GitHub Advisory Database in OSV format.

The cache lives on the `critic-vuln-db` compose volume at
`/var/cache/critic-vuln-db`. The workbench mounts it
read-only; only the sync writes it. Every piece downloads
to a staging directory and moves into place after a shape
check, so a failed sync never tears the cache: the
previous copy keeps serving, and the script exits non-zero
naming the failure. Run it nightly from the host's cron
through the compose ops profile:

```sh
17 3 * * * cd /home/server/critic-workbench/deploy && \
  docker compose --profile ops run --rm vuln-db-sync
```

## How verify-tools.sh proves the image

Run `sh deploy/tools/verify-tools.sh` (or pass an image name as
the first argument; the default is `deploy-critic-tools:local`).
For every installed tool the script starts the image once with
the tool's own version command and captures what it prints. A
tool counts as OK only when the run exits zero and prints real
version text: no output, no OK. A tool that should be present
and fails either test is reported MISSING, by name, and the
script exits non zero. The 15 excluded tools are printed as
EXCLUDED lines and counted separately, so a recorded decision
never hides inside the failure count and a real failure never
hides inside the exclusions.

The script is a proof tool in the house sense: it was checked
with `sh -n` before it ever met an image, it fails loud, and its
counts separate passed, missing, and excluded instead of folding
them into one reassuring number.

## License note

Every tool here is openly licensed, and each tool's license is
recorded in the T-H.22 tool catalog entry before the tool ships
in a run. The copyleft tools get one uniform treatment, the one
the T-H.22 spec names: TruffleHog (AGPL-3.0) and Blinter
(AGPL-3.0-or-later) ship as separate binaries that the runner
invokes as programs, never linked into the workbench, never
redistributed as part of it. ShellCheck and Hadolint (GPL-3.0)
and OpenGrep and Semgrep (LGPL-2.1) get exactly the same
handling: separate program, invoked, never linked. That boundary
is also simply how the runner already works with every pack tool,
so the license rule costs no special machinery.

## Honest limits

- The image is built and wired in production: it is the
  workbench runtime base (see "Why this image exists" above)
  and the vuln-db-sync service's image. An earlier version of
  this README called the wave definition only; that stopped
  being true before release 1.20.0.
- The T-I.18 / T-I.19 wave (Go Precheck Toolpack v2, scanner
  upgrades, threat database sync) is included in the built
  image, and the rebuild's `verify-tools.sh` pass at
  `48 OK, 0 MISSING, 15 EXCLUDED` is recorded in
  CHECKSUMS.md from the server build of 2026-11-29.
- Release asset names in the download URLs follow each project's
  published layout as of this writing; every build confirms
  each one, and any miss fails that build loudly at the
  download line rather than shipping a partial toolbox.
- Downloads are pinned twice: by version in the Dockerfile
  and by the sha256 values recorded in CHECKSUMS.md from the
  measured build. verify-tools.sh is the standing proof that
  a rebuilt image still carries what the checksums name.
- Tools route by repo inventory at run time: a tool being
  present in this image does not mean it runs on every repo,
  only on repos whose files call for it, and a tool that is
  missing or broken at run time degrades to a named
  "skipped, not passed" step, never a silent pass.
