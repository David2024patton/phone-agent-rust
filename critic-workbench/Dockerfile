# Cortex Critic Workbench server image (Phase 6 deploy).
# Multi-stage: build with the Go toolchain, ship a minimal Alpine
# runtime. tzdata is included on purpose: the tagging module loads
# America/New_York for ingest dates and must not fall back to UTC.
# tesseract-ocr (with its English data package) is the OCR engine
# the parse package shells out to for image uploads; it is present
# here so OCR is on in deployment and absent on plain dev machines,
# which is exactly the fallback the parse OCR seam is built around.
ARG RUNTIME_BASE=debian:12.11-slim
FROM golang:1.25-alpine AS build
WORKDIR /src
# git is a build-stage tool only: the runner's fixture
# tests shell out to it.
RUN apk add --no-cache git
COPY go.mod go.sum ./
RUN go mod download
COPY cmd ./cmd
COPY internal ./internal
# The app source rides into the build stage for one
# reason: a workbench guard test reads the dashboard
# screen source to pin the client message cap against
# the real client code. Without the tree that test
# fails on a missing file, as the item 2 simulation
# proved.
COPY flutter-app ./flutter-app
# The build gate (Lane 5 item 2, Critic 7, 2026-12-07):
# vet and the test suite run in the build stage, so a red
# suite fails the image build instead of shipping. The
# suite runs in -short mode here on purpose: the full
# suite's self-referential runner test
# (TestRunWorkbenchRepoItself) needs a real git checkout
# and runs a second full gate inside itself, which an
# image build context is not; the full gate, that test
# included, runs in CI through scripts/check.sh (item 1).
# The 30m timeout replaces the 10m default: the
# workbench package alone can pass that mark on a
# loaded builder, as the item 2 simulation showed.
RUN go vet ./...
# Companion branch guard (adoption group 1, 2026-12-09):
# the Go tests live on the lab companion branch, and the
# build context must be the assembled tree (main plus the
# companion overlay; see docs/RUNBOOK.md, Build prep). A
# bare main checkout carries no internal test files, and
# go test over a testless tree exits green while testing
# nothing, so the build refuses by name here instead of
# shipping an image whose suite never ran. The counts are
# taken per tree (internal and cmd separately), so a tree
# missing either suite refuses by name: a combined count
# would let the cmd files still on main mask the absent
# internal suite until the cmd tests move in group 2.
RUN internalcount=$(find internal -name '*_test.go' | wc -l | tr -d ' '); \
    cmdcount=$(find cmd -name '*_test.go' | wc -l | tr -d ' '); \
    echo "build tree Go test files: internal $internalcount, cmd $cmdcount"; \
    if [ "$internalcount" -eq 0 ]; then \
      echo "docker build refusal: the build tree carries no internal Go test files, so the internal suite would never run in-image; the build context must be the assembled tree (main plus the lab companion overlay), not a bare main checkout" >&2; \
      exit 1; \
    fi; \
    if [ "$cmdcount" -eq 0 ]; then \
      echo "docker build refusal: the build tree carries no cmd Go test files, so the cmd suite would never run in-image; the build context must be the assembled tree (main plus the lab companion overlay), not a bare main checkout" >&2; \
      exit 1; \
    fi
RUN go test -short -count=1 -timeout 30m ./...
RUN CGO_ENABLED=0 go build -trimpath -o /out/workbench ./cmd/workbench
# Gate run stamp (Lane 6 item 8): the gate run that cleared
# this build (scripts/check.sh mints or receives the ID)
# is written into the image, and the server names it in
# its boot log (config GateRunID). An unstamped local
# build writes an empty file, which the boot log reports
# as "unstamped" rather than inventing an ID.
ARG GATE_RUN_ID=
RUN printf '%s' "$GATE_RUN_ID" > /out/gate-run-id

FROM ${RUNTIME_BASE} AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates git tzdata tesseract-ocr tesseract-ocr-eng \
    && rm -rf /var/lib/apt/lists/* \
    && (id -u workbench >/dev/null 2>&1 || useradd -m -u 10001 workbench)
COPY --from=build /out/workbench /usr/local/bin/workbench
# The gate run stamp (Lane 6 item 8): read by config at
# boot from this exact path and named in the boot log.
COPY --from=build /out/gate-run-id /app/gate-run-id
# The rule engine artifact (TODO T-I.5): built on the host by
# engine/build-wasm.sh before the image build, hosted by the
# Go binary in wazero interpreter mode. The server's
# CRITIC_ENGINE_WASM_SHA256 pin must equal this file's real
# digest; on a mismatch the engine refuses to run (fail
# closed) and the boot log says so.
COPY engine/dist/critic_engine.wasm /app/engine/critic_engine.wasm
RUN chmod a+r /app/engine/critic_engine.wasm
# The Flutter web build is produced on the host before the image
# build (see flutter-app/README.md) and served by the Go binary.
COPY flutter-app/build/web /app/web
# Every web file must be readable by the workbench user below.
# Asset files that arrive with owner-only permissions (mode 600,
# as generated artwork did on 2026-11-05) otherwise make the file
# server answer 403 while the rest of the app loads fine, which
# showed up live as poster art silently missing from the tiles.
RUN chmod -R a+rX /app/web
# The pack bundle store root (Lane B, release 1.40.0): the
# packbuild module stores verified bundles under
# CRITIC_PACK_BUNDLE_DIR, whose default is this path. It is
# created here owned by the runtime user so the store can
# write; compose mounts a named volume over it, and Docker
# seeds a fresh volume with this directory's ownership.
RUN mkdir -p /var/lib/critic-workbench/pack-bundles \
    && chown -R workbench:workbench /var/lib/critic-workbench
USER workbench
EXPOSE 8098
ENTRYPOINT ["/usr/local/bin/workbench"]
