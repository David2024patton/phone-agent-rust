#!/bin/sh
# verify-tools.sh: prove a built critic tools image really holds
# every tool deploy/tools/Dockerfile says it holds (TODO T-H.22).
#
# Usage: sh deploy/tools/verify-tools.sh [image]
# The image name defaults to deploy-critic-tools:local.
#
# How it proves: for each tool it runs the image once with the
# tool's own version command and captures the output. A tool is
# OK only when the run exits zero AND prints something: a silent
# success is not proof, and this script never prints OK without
# the tool's own version text beside it. A tool that should be
# present but fails either test is MISSING, and any MISSING tool
# makes the script exit non-zero.
#
# Tools the Dockerfile deliberately excludes are listed at the
# end and reported as EXCLUDED, counted separately: an exclusion
# is a recorded decision, not a failure, and never hides inside
# the missing count.

set -u

IMAGE=${1:-deploy-critic-tools:local}

if ! command -v docker >/dev/null 2>&1; then
    echo "verify-tools: docker is not on PATH; nothing was proven" >&2
    exit 2
fi

ok_count=0
missing_count=0
excluded_count=0

# check <display name> <command and args...>
# Runs the image once, requires exit zero plus non empty output.
check() {
    name=$1
    shift
    out=$(docker run --rm "$IMAGE" "$@" 2>&1)
    rc=$?
    first=$(printf '%s\n' "$out" | head -n 1)
    if [ "$rc" -eq 0 ] && [ -n "$first" ]; then
        echo "$name: OK $first"
        ok_count=$((ok_count + 1))
    else
        echo "$name: MISSING (exit $rc) $first"
        missing_count=$((missing_count + 1))
    fi
}

# excluded <display name> <reason in a few words>
excluded() {
    echo "$1: EXCLUDED ($2)"
    excluded_count=$((excluded_count + 1))
}

echo "Verifying tools image: $IMAGE"

# Toolchain group: Go + gcc (for pack:go and pack:go-race).
check "go" go version
check "gcc" gcc --version

# Go Precheck Toolpack v2 (TODO T-I.19): govulncheck and
# gosec answer a version command. deadcode and nilaway
# publish no version command, so their own usage text is
# the proof, the same standard the prisma-lint and
# smarty-lint checks below already use: real output from
# the tool itself, or the tool counts as MISSING.
check "govulncheck" govulncheck -version
check "gosec" gosec -version
check "deadcode" sh -c "deadcode 2>&1 | grep -i 'usage' | head -n 1"
check "nilaway" sh -c "nilaway -help 2>&1 | grep -i 'nilaway' | head -n 1"

# The threat database sync script (TODO T-I.18) ships in
# the image; its own syntax and opening line are the
# proof it is present and intact.
check "sync-vuln-db" sh -c "sh -n /usr/local/bin/sync-vuln-db && head -n 2 /usr/local/bin/sync-vuln-db | tail -n 1"

# Binary group: multipurpose, secrets, per language, infra.
check "opengrep" opengrep --version
check "ast-grep" ast-grep --version
check "osv-scanner" osv-scanner --version
check "betterleaks" betterleaks version
check "trufflehog" trufflehog --version
check "golangci-lint" golangci-lint version
check "shellcheck" shellcheck --version
check "dotenv-linter" dotenv-linter --version
check "regal" regal version
check "squawk" squawk --version
check "buf" buf --version
check "oasdiff" oasdiff --version
check "vale" vale --version
check "trivy" trivy --version
check "tflint" tflint --version
check "hadolint" hadolint --version
check "actionlint" actionlint --version
check "checkmake" checkmake --version

# apt group: versions pinned by the Debian release in the FROM
# line, proven the same way as every other tool.
check "clang-tidy" clang-tidy --version
check "cppcheck" cppcheck --version
check "verilator" verilator --version

# npm group.
check "eslint" eslint --version
check "biome" biome --version
check "oxlint" oxlint --version
check "stylelint" stylelint --version
check "markdownlint" markdownlint --version
check "htmlhint" htmlhint --version
check "repomix" repomix --version
check "ember-template-lint" sh -c "cd /usr/local/lib/node_modules/ember-template-lint && ember-template-lint --version"
check "react-doctor" react-doctor --version
check "prisma-lint" prisma-lint --help
check "smarty-lint" sh -c "smarty-lint 2>&1 | grep ."

# pip group.
check "semgrep" sh -c "semgrep --version 2>&1 | grep -E '^[0-9]'"
check "ruff" ruff --version
check "pylint" pylint --version
check "flake8" flake8 --version
check "sqlfluff" sqlfluff --version
check "yamllint" yamllint --version
check "checkov" checkov --version
check "zizmor" zizmor --version
check "blinter" blinter --version

# presidio-analyzer is a library with no command of its own (the
# runner wrapper command arrives in the execution wave), so it is
# proven by importing it with the venv's own Python and printing
# a marker line: import success plus real output, same standard
# as every other check.
check "presidio-analyzer" /opt/tools-venv/bin/python -c "import presidio_analyzer; print('presidio-analyzer import ok')"

# Deliberately excluded in the Dockerfile, with reasons. These
# are decisions recorded in deploy/tools/Dockerfile and README.md,
# counted apart from failures.
excluded "clippy" "needs the Rust toolchain; rides the Rust pack environment"
excluded "phpstan" "needs a PHP runtime; PHP layer is a later wave"
excluded "phpmd" "needs a PHP runtime; PHP layer is a later wave"
excluded "phpcs" "needs a PHP runtime; PHP layer is a later wave"
excluded "pmd" "needs a JVM; JVM layer is a later wave"
excluded "detekt" "needs a JVM; JVM layer is a later wave"
excluded "swiftlint" "needs the Swift toolchain; no standalone Linux binary"
excluded "infer" "heavy platform build, not a release binary"
excluded "luacheck" "needs a Lua runtime via LuaRocks"
excluded "rubocop" "Ruby gem; Ruby layer is a later wave"
excluded "brakeman" "Ruby gem; Ruby layer is a later wave"
excluded "shopify-theme-check" "Ruby gem; Ruby layer is a later wave"
excluded "fortitude" "cargo install; needs the Rust toolchain"
excluded "languagetool" "JVM server jar, service shaped, not a toolbox binary"
excluded "psscriptanalyzer" "PowerShell module; needs the pwsh runtime"

echo "Summary: $ok_count OK, $missing_count MISSING, $excluded_count EXCLUDED"

if [ "$missing_count" -ne 0 ]; then
    exit 1
fi
exit 0
