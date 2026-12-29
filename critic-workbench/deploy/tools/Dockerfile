# Critic tools image (TODO T-H.22, wave 2a: definition only).
#
# What this is: a toolbox image carrying the runnable open source
# tools from CodeRabbit's published tool catalog
# (docs.coderabbit.ai/tools/list, read 2026-11-09), each pinned to
# one exact version. The tools route by repo inventory exactly like
# the T-H.21 packs do: scripts first, critics after.
#
# Why its own image: the workbench server image (the root
# Dockerfile) is Alpine and deliberately minimal, and the runner
# executes its packs inside the workbench process with a scrubbed
# PATH of /usr/local/bin:/usr/bin:/bin. These tools are how the
# routed binaries will exist in deployment: a later compose wave
# mounts or copies this image's /usr/local/bin and /opt into the
# runner's environment. Until that wiring wave lands, this image
# changes nothing in production.
#
# This is a toolbox, not a service: it has no server to run, so it
# ends in a plain shell CMD instead of an ENTRYPOINT. It runs as
# root because a toolbox that other stages copy files out of needs
# no runtime identity of its own, and nothing executes it as a
# network facing service.
#
# Download hygiene, stated plainly: every download below is HTTPS
# from the project's own official release location (GitHub releases
# for the binary group, nodejs.org for Node, PyPI and npm for the
# package groups) and every version is pinned in the ARG block.
# Checksum pinning lands with the first real build: the build
# records each artifact's sha256 in deploy/tools/CHECKSUMS.md next
# to this file, and deploy/tools/verify-tools.sh proves the built
# image by running every tool in it. No placeholder checksums are
# written here, because a checksum nobody measured is worse than
# none: it teaches people to trust a number that means nothing.
FROM debian:12.11-slim

LABEL org.opencontainers.image.title="critic-tools" \
      org.opencontainers.image.description="Cortex Critic Workbench runner tools image: the CodeRabbit catalog's runnable open source analyzers, pinned." \
      org.opencontainers.image.vendor="AlphaFlux" \
      net.alphaflux.critic.tools.format-version="1" \
      net.alphaflux.critic.tools.todo="T-H.22"

# ------------------------------------------------------------------
# Pinned versions. One ARG per tool or toolchain, bumped one at a
# time, never by floating a tag. The package groups (pip and npm)
# pin inline at their install lines so the pin sits next to the
# command that uses it; the binary group pins here because its
# download URLs are built from these values.
# ------------------------------------------------------------------
ARG NODE_VERSION=22.18.0
ARG GO_VERSION=1.24.4
ARG GOLANGCI_LINT_VERSION=2.1.6
ARG TRUFFLEHOG_VERSION=3.88.0
ARG BETTERLEAKS_VERSION=1.9.0
ARG OSV_SCANNER_VERSION=2.2.0
ARG AST_GREP_VERSION=0.38.0
ARG OPENGREP_VERSION=1.31.0
ARG SHELLCHECK_VERSION=0.10.0
ARG HADOLINT_VERSION=2.12.0
ARG ACTIONLINT_VERSION=1.7.7
ARG CHECKMAKE_VERSION=0.2.2
ARG BUF_VERSION=1.55.1
ARG TFLINT_VERSION=0.58.1
ARG TRIVY_VERSION=0.76.2
ARG DOTENV_LINTER_VERSION=3.3.0
ARG VALE_VERSION=3.7.1
ARG SQUAWK_VERSION=1.4.0
ARG OASDIFF_VERSION=1.11.0
ARG REGAL_VERSION=0.34.0

ENV DEBIAN_FRONTEND=noninteractive

# ------------------------------------------------------------------
# Base packages, plus the three catalog tools Debian itself ships.
#
# git is here because the secret scanners read git history, and
# unzip and xz-utils are here because release archives arrive as
# .zip and .tar.xz. python3 and python3-venv carry the pip group
# further down.
#
# apt tools: Clang-Tidy, Cppcheck, and Verilator are small, well
# kept Debian packages, so they ride apt instead of release
# downloads. Their versions are pinned by the Debian release in
# the FROM line (bookworm), which is the honest pin for distro
# packages: the Dockerfile names the distro, the distro names the
# tool versions, and CHECKSUMS.md records them at first build.
# ------------------------------------------------------------------
RUN apt-get update \
 && apt-get install -y --no-install-recommends \
      ca-certificates \
      curl \
      git \
      unzip \
      xz-utils \
      python3 \
      python3-venv \
      gcc \
      g++ \
      make \
      libc6-dev \
      clang-tidy \
      cppcheck \
      verilator \
 && rm -rf /var/lib/apt/lists/*

# ------------------------------------------------------------------
# Binary group, part 1: multipurpose scanners and secret hunters.
# Official release binaries from each project's GitHub releases.
# ------------------------------------------------------------------
RUN set -eu; cd /tmp \
 # Semgrep's sibling engine OpenGrep: a single self contained
 # manylinux binary on the opengrep/opengrep releases page.
 && curl -fsSL -o /usr/local/bin/opengrep \
      "https://github.com/opengrep/opengrep/releases/download/v${OPENGREP_VERSION}/opengrep_manylinux_x86" \
 && chmod 0755 /usr/local/bin/opengrep \
 # ast-grep: the release zip carries the ast-grep binary (and its
 # sg alias). Binary route chosen over the @ast-grep/cli npm
 # package: one pinned artifact, no dependence on npm's platform
 # optional-dependency resolution inside a scrubbed sandbox.
 && curl -fsSL -o ast-grep.zip \
      "https://github.com/ast-grep/ast-grep/releases/download/${AST_GREP_VERSION}/app-x86_64-unknown-linux-gnu.zip" \
 && unzip -o ast-grep.zip -d ast-grep-bin \
 && install -m 0755 ast-grep-bin/ast-grep /usr/local/bin/ast-grep \
 # OSV-Scanner: Google's vulnerability scanner ships as one bare
 # binary per platform on google/osv-scanner releases.
 && curl -fsSL -o /usr/local/bin/osv-scanner \
      "https://github.com/google/osv-scanner/releases/download/v${OSV_SCANNER_VERSION}/osv-scanner_linux_amd64" \
 && chmod 0755 /usr/local/bin/osv-scanner \
 # Betterleaks: the Gitleaks author's successor (Gitleaks itself
 # is feature frozen), a single Go binary, asset layout mirroring
 # Gitleaks' own. Betterleaks is the spec's pick; Gitleaks stays
 # the named fallback only if a future Betterleaks release drops
 # its standalone Linux binary.
 && curl -fsSL -o betterleaks.tar.gz \
      "https://github.com/betterleaks/betterleaks/releases/download/v${BETTERLEAKS_VERSION}/betterleaks_${BETTERLEAKS_VERSION}_linux_x64.tar.gz" \
 && mkdir betterleaks-bin && tar -xzf betterleaks.tar.gz -C betterleaks-bin \
 && install -m 0755 betterleaks-bin/betterleaks /usr/local/bin/betterleaks \
 # TruffleHog: AGPL-3.0. It ships here as a separate binary that
 # the runner invokes, never linked, exactly as the T-H.22 spec
 # requires for AGPL tools.
 && curl -fsSL -o trufflehog.tar.gz \
      "https://github.com/trufflesecurity/trufflehog/releases/download/v${TRUFFLEHOG_VERSION}/trufflehog_${TRUFFLEHOG_VERSION}_linux_amd64.tar.gz" \
 && mkdir trufflehog-bin && tar -xzf trufflehog.tar.gz -C trufflehog-bin \
 && install -m 0755 trufflehog-bin/trufflehog /usr/local/bin/trufflehog \
 && rm -rf /tmp/ast-grep.zip /tmp/ast-grep-bin /tmp/betterleaks.tar.gz \
      /tmp/betterleaks-bin /tmp/trufflehog.tar.gz /tmp/trufflehog-bin

# ------------------------------------------------------------------
# Binary group, part 2: per language linters with release binaries.
# ------------------------------------------------------------------
RUN set -eu; cd /tmp \
 # golangci-lint: the Go linter aggregator; its tarball nests the
 # binary one directory deep, hence the strip-components.
 && curl -fsSL -o golangci-lint.tar.gz \
      "https://github.com/golangci/golangci-lint/releases/download/v${GOLANGCI_LINT_VERSION}/golangci-lint-${GOLANGCI_LINT_VERSION}-linux-amd64.tar.gz" \
 && mkdir golangci-bin && tar -xzf golangci-lint.tar.gz -C golangci-bin --strip-components=1 \
 && install -m 0755 golangci-bin/golangci-lint /usr/local/bin/golangci-lint \
 # ShellCheck: GPL-3.0, shipped as a separate invoked binary like
 # the AGPL tools above.
 && curl -fsSL -o shellcheck.tar.xz \
      "https://github.com/koalaman/shellcheck/releases/download/v${SHELLCHECK_VERSION}/shellcheck-v${SHELLCHECK_VERSION}.linux.x86_64.tar.xz" \
 && mkdir shellcheck-bin && tar -xJf shellcheck.tar.xz -C shellcheck-bin --strip-components=1 \
 && install -m 0755 shellcheck-bin/shellcheck /usr/local/bin/shellcheck \
 # Dotenv Linter: a Rust binary (dotenv-linter/dotenv-linter
 # releases), which is why it sits in this group and not in pip.
 && curl -fsSL -o dotenv-linter.tar.gz \
      "https://github.com/dotenv-linter/dotenv-linter/releases/download/v${DOTENV_LINTER_VERSION}/dotenv-linter-linux-x86_64.tar.gz" \
 && mkdir dotenv-bin && tar -xzf dotenv-linter.tar.gz -C dotenv-bin \
 && install -m 0755 dotenv-bin/dotenv-linter /usr/local/bin/dotenv-linter \
 # Regal: the Rego (Open Policy Agent) linter, one bare binary.
 && curl -fsSL -o /usr/local/bin/regal \
      "https://github.com/open-policy-agent/regal/releases/download/v${REGAL_VERSION}/regal_Linux_x86_64" \
 && chmod 0755 /usr/local/bin/regal \
 # Squawk: the Postgres migration linter, one bare binary.
 && curl -fsSL -o /usr/local/bin/squawk \
      "https://github.com/sbdchd/squawk/releases/download/v${SQUAWK_VERSION}/squawk-linux-x64" \
 && chmod 0755 /usr/local/bin/squawk \
 # Buf: the Protobuf linter and breaking change checker, one
 # bare binary on bufbuild/buf releases.
 && curl -fsSL -o /usr/local/bin/buf \
      "https://github.com/bufbuild/buf/releases/download/v${BUF_VERSION}/buf-Linux-x86_64" \
 && chmod 0755 /usr/local/bin/buf \
 # oasdiff: the OpenAPI diff and breaking change checker, a Go
 # binary in a release tarball.
 && curl -fsSL -o oasdiff.tar.gz \
      "https://github.com/oasdiff/oasdiff/releases/download/v${OASDIFF_VERSION}/oasdiff_${OASDIFF_VERSION}_linux_amd64.tar.gz" \
 && mkdir oasdiff-bin && tar -xzf oasdiff.tar.gz -C oasdiff-bin \
 && install -m 0755 oasdiff-bin/oasdiff /usr/local/bin/oasdiff \
 # Vale: the prose linter, binary at the tarball root.
 && curl -fsSL -o vale.tar.gz \
      "https://github.com/errata-ai/vale/releases/download/v${VALE_VERSION}/vale_${VALE_VERSION}_Linux_64-bit.tar.gz" \
 && mkdir vale-bin && tar -xzf vale.tar.gz -C vale-bin \
 && install -m 0755 vale-bin/vale /usr/local/bin/vale \
 && rm -rf /tmp/golangci-lint.tar.gz /tmp/golangci-bin \
      /tmp/shellcheck.tar.xz /tmp/shellcheck-bin \
      /tmp/dotenv-linter.tar.gz /tmp/dotenv-bin \
      /tmp/oasdiff.tar.gz /tmp/oasdiff-bin /tmp/vale.tar.gz /tmp/vale-bin

# ------------------------------------------------------------------
# Binary group, part 3: infrastructure and CI file checkers.
# ------------------------------------------------------------------
RUN set -eu; cd /tmp \
 # Trivy: the infrastructure and dependency scanner (Checkov's
 # pip install further down is the other half of this pair).
 && curl -fsSL -o trivy.tar.gz \
      "https://github.com/aquasecurity/trivy/releases/download/v${TRIVY_VERSION}/trivy_${TRIVY_VERSION}_Linux-64bit.tar.gz" \
 && mkdir trivy-bin && tar -xzf trivy.tar.gz -C trivy-bin \
 && install -m 0755 trivy-bin/trivy /usr/local/bin/trivy \
 # TFLint: the Terraform linter, binary at the zip root.
 && curl -fsSL -o tflint.zip \
      "https://github.com/terraform-linters/tflint/releases/download/v${TFLINT_VERSION}/tflint_linux_amd64.zip" \
 && unzip -o tflint.zip -d tflint-bin \
 && install -m 0755 tflint-bin/tflint /usr/local/bin/tflint \
 # Hadolint: the Dockerfile linter, one bare binary.
 && curl -fsSL -o /usr/local/bin/hadolint \
      "https://github.com/hadolint/hadolint/releases/download/v${HADOLINT_VERSION}/hadolint-Linux-x86_64" \
 && chmod 0755 /usr/local/bin/hadolint \
 # actionlint: the GitHub Actions workflow linter, binary at the
 # tarball root.
 && curl -fsSL -o actionlint.tar.gz \
      "https://github.com/rhysd/actionlint/releases/download/v${ACTIONLINT_VERSION}/actionlint_${ACTIONLINT_VERSION}_linux_amd64.tar.gz" \
 && mkdir actionlint-bin && tar -xzf actionlint.tar.gz -C actionlint-bin \
 && install -m 0755 actionlint-bin/actionlint /usr/local/bin/actionlint \
 # checkmake: the Makefile linter, one bare binary. Its release
 # tags carry no leading v, and neither does this URL.
 && curl -fsSL -o /usr/local/bin/checkmake \
      "https://github.com/mrtazz/checkmake/releases/download/${CHECKMAKE_VERSION}/checkmake-${CHECKMAKE_VERSION}.linux.amd64" \
 && chmod 0755 /usr/local/bin/checkmake \
 && rm -rf /tmp/trivy.tar.gz /tmp/trivy-bin /tmp/tflint.zip \
      /tmp/tflint-bin /tmp/actionlint.tar.gz /tmp/actionlint-bin

# ------------------------------------------------------------------
# Go toolchain (for pack:go and pack:go-race inside the runner).
# Extracted to /usr/local/go with go and gofmt symlinked into
# /usr/local/bin so the runner's scrubbed PATH finds them.
# ------------------------------------------------------------------
RUN set -eu; cd /tmp \
 && curl -fsSL -o go.tar.gz \
      "https://go.dev/dl/go${GO_VERSION}.linux-amd64.tar.gz" \
 && tar -xzf go.tar.gz -C /usr/local \
 && rm -f /tmp/go.tar.gz \
 && ln -sf /usr/local/go/bin/go /usr/local/bin/go \
 && ln -sf /usr/local/go/bin/gofmt /usr/local/bin/gofmt

# ------------------------------------------------------------------
# Go Precheck Toolpack v2 (TODO T-I.19): the four Go analyzers
# the runner's Go toolpack adds beside golangci-lint. Three are
# go install tools pinned here like every other version in this
# file; a wrong pin fails the build loudly at its install line,
# which is how the first build confirms each one. NilAway
# publishes no version tags, so its route is @latest with the
# pin landing at build time: the exact module version the
# build resolves is what CHECKSUMS.md records, the same
# honesty rule as the catalog's latest-pinned-at-image-build
# entries. GOBIN puts all four on the scrubbed PATH directly.
# ------------------------------------------------------------------
ARG GOVULNCHECK_VERSION=v1.1.4
ARG GOSEC_VERSION=v2.22.9
ARG DEADCODE_VERSION=v0.38.0
RUN set -eu; export GOBIN=/usr/local/bin \
 && go install golang.org/x/vuln/cmd/govulncheck@${GOVULNCHECK_VERSION} \
 && go install github.com/securego/gosec/v2/cmd/gosec@${GOSEC_VERSION} \
 && go install golang.org/x/tools/cmd/deadcode@${DEADCODE_VERSION} \
 && go install go.uber.org/nilaway/cmd/nilaway@latest

# ------------------------------------------------------------------
# Threat database sync (TODO T-I.18): the sync script ships in
# this image so the compose vuln-db-sync service runs exactly
# the script this directory documents, and an operator can run
# it by hand from the toolbox the same way.
# ------------------------------------------------------------------
COPY sync-vuln-db.sh /usr/local/bin/sync-vuln-db
RUN chmod 0755 /usr/local/bin/sync-vuln-db

# ------------------------------------------------------------------
# Node.js (pinned tarball from nodejs.org, extracted into
# /usr/local so node, npm, and every global package binary land on
# the scrubbed PATH the runner gives its children), then the npm
# group. Global installs go to npm's default prefix under
# /usr/local, so their binaries land in /usr/local/bin directly.
# ------------------------------------------------------------------
RUN set -eu; cd /tmp \
 && curl -fsSL -o node.tar.xz \
      "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-x64.tar.xz" \
 && tar -xJf node.tar.xz -C /usr/local --strip-components=1 \
 && rm -f /tmp/node.tar.xz \
 && npm install -g --no-fund --no-audit \
      eslint@9.32.0 \
      @biomejs/biome@2.1.2 \
      oxlint@1.9.0 \
      stylelint@16.23.0 \
      markdownlint-cli@0.45.0 \
      htmlhint@1.6.3 \
      ember-template-lint@7.9.0 \
      react-doctor@0.9.18 \
      prisma-lint@0.13.1 \
      repomix@1.19.0 \
      @modix/smarty-lint@0.3.3 \
 && target=$(readlink -f /usr/local/bin/smarty-lint) \
 && if ! head -n 1 "$target" | grep -q '^#!'; then sed -i '1i #!/usr/bin/env node' "$target"; fi
# npm group notes, one per non obvious pick:
# - markdownlint-cli is the command line face of the catalog's
#   markdownlint entry; its binary is named markdownlint.
# - React Doctor and Prisma Lint are pinned at the exact versions
#   CodeRabbit's own tool pages name (0.9.18 and 0.13.1), because
#   both are young tools whose rules still move between releases.
# - smarty-lint is the modix JavaScript implementation CodeRabbit
#   links to, at its 0.3.3; the older PHP program of the same name
#   is a different tool and is not what the catalog means.
# - repomix is the pack build module's packer (Lane B, release
#   1.40.0): the workbench runtime layers on this image, so the
#   pinned binary is what CRITIC_REPOMIX_CMD=repomix resolves to
#   in production instead of an unpinned npx fetch at run time.

# ------------------------------------------------------------------
# pip group: one virtual environment at /opt/tools-venv holding
# every Python tool, each pinned, with its console scripts linked
# into /usr/local/bin so the runner's scrubbed PATH finds them.
# A venv keeps the tools' dependency sets off the system Python
# and lets a later wave replace the whole set by replacing /opt.
# ------------------------------------------------------------------
RUN python3 -m venv /opt/tools-venv \
 && /opt/tools-venv/bin/pip install --no-cache-dir \
      semgrep==1.120.0 \
      ruff==0.12.0 \
      pylint==3.3.7 \
      flake8==7.3.0 \
      sqlfluff==3.4.0 \
      yamllint==1.37.1 \
      checkov==3.2.382 \
      zizmor==1.12.0 \
      presidio-analyzer==2.2.357 \
      blinter==1.1.63 \
 && ln -s /opt/tools-venv/bin/semgrep /usr/local/bin/semgrep \
 && ln -s /opt/tools-venv/bin/ruff /usr/local/bin/ruff \
 && ln -s /opt/tools-venv/bin/pylint /usr/local/bin/pylint \
 && ln -s /opt/tools-venv/bin/flake8 /usr/local/bin/flake8 \
 && ln -s /opt/tools-venv/bin/sqlfluff /usr/local/bin/sqlfluff \
 && ln -s /opt/tools-venv/bin/yamllint /usr/local/bin/yamllint \
 && ln -s /opt/tools-venv/bin/checkov /usr/local/bin/checkov \
 && ln -s /opt/tools-venv/bin/zizmor /usr/local/bin/zizmor \
 && ln -s /opt/tools-venv/bin/blinter /usr/local/bin/blinter
# pip group notes:
# - Semgrep is pip's route (its release page ships no standalone
#   Linux binary; the manylinux wheels are the real distribution),
#   which is why it sits here and not in the binary group.
# - zizmor, the GitHub Actions security auditor, is likewise a
#   PyPI tool first (prebuilt wheels), so pip is its true route
#   even though source builds exist.
# - Checkov is heavy (it pulls a full policy engine and its cloud
#   provider schemas). It is included anyway: pip is its real
#   distribution route and the catalog lists it.
# - presidio-analyzer is a library, not a command: the package is
#   installed so the execution wave can ship a small runner
#   wrapper command that calls it. There is deliberately no
#   presidio symlink above, because there is no console script to
#   link yet; verify-tools.sh proves it by import instead.
# - Blinter (Windows batch file linter) is AGPL-3.0-or-later and,
#   like the other copyleft tools here, is only ever invoked as a
#   separate program, never linked.

# ------------------------------------------------------------------
# Deliberately excluded catalog tools. Every T-H.22 tool that is
# not installed above is named here with its reason, so the
# catalog coverage is auditable from this file alone. None of
# these is a silent omission; each waits on a toolchain layer
# this image does not carry.
#
# - Clippy: it is a component of the Rust toolchain, not a
#   standalone program; it rides the Rust pack environment that
#   already runs cargo check, and a tools image without rustc
#   cannot hold a working Clippy.
# - PHPStan, PHPMD, PHPCS: all three need a PHP runtime (and
#   Composer for sane installs). No PHP layer exists yet; a PHP
#   layer is a later wave if PHP repos ever route here.
# - PMD and detekt: both run on the JVM. No Java runtime is in
#   this image; a JVM layer is a later wave, same shape as PHP.
# - SwiftLint: it is built with and for the Swift toolchain and
#   its supported home is macOS; there is no sensible standalone
#   Linux binary to pin.
# - Infer: Facebook's analyzer is a heavy platform build (OCaml
#   plus per language front ends), not a release binary; faking
#   an install would be worse than naming it excluded.
# - Luacheck: distributed through LuaRocks and needs a Lua
#   runtime; no Lua layer exists yet.
# - RuboCop, Brakeman, Shopify Theme Check: Ruby gems, all three.
#   They wait on a Ruby layer, a later wave if Ruby repos route
#   here; Theme Check is named with its group, not forgotten.
# - Fortitude (the Fortran linter): distributed as a cargo
#   install, so it needs the Rust toolchain this image excludes
#   for the same reason as Clippy.
# - LanguageTool: the checker itself is a JVM server jar, heavy
#   and service shaped, the opposite of a toolbox binary; Vale
#   above covers prose linting in this wave.
# - PSScriptAnalyzer: a PowerShell module; it needs the pwsh
#   runtime, which is another toolchain layer this image does
#   not carry yet.
# ------------------------------------------------------------------

# Root is the toolbox's identity: files are copied out of this
# image by later waves, and nothing runs it as a service.
USER root
WORKDIR /tmp
CMD ["bash"]
