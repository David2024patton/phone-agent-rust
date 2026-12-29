# Cortex Critic Workbench Flutter App

Flutter Web frontend for the Cortex Critic Workbench. It uses the same origin as the Go server, so login, first run setup, and API key calls need no separate API host configuration.

## What is wired

- Landing, log in, and first run setup screens
- Authenticated workbench shell with Runs, Cortex Upload, Keys, and Cortex tabs
- Fully functional API key list, creation, one time plaintext display, and revoke flow against `/api/keys`
- Honest placeholders for run and upload endpoints that do not exist yet

The Runs tab does not invent runs. The Cortex Upload tab can build a local staging list, but it does not send selected files because the upload endpoint is not live.

## Fonts

The pubspec declares Roboto Regular and Roboto Bold. Both files are vendored in this repo (Lane 11, T-B.21) at the paths the pubspec names:

```text
assets/fonts/Roboto-Regular.ttf
assets/fonts/Roboto-Bold.ttf
```

They are the Roboto v51 files from Google Fonts, sha256 35757eaa996b3359022f47f164a67ee9eac04971af24c5b8fbd4b89e844ff190 (Regular) and dece7c71bbe61710787f0839c722c65e87355dd2eb4a823e6b5488121ff81e4b (Bold); the CI gate verifies those hashes on every run. Roboto is Apache License 2.0; the license text sits beside the fonts as assets/fonts/LICENSE-Apache-2.0.txt. A fresh clone builds and tests with no font step. Do not substitute different font files without updating the pinned hashes in .github/workflows/gate.yml and this note in the same commit.

## Build on ubuntu-server

From this directory on ubuntu-server:

```bash
~/toolchain/flutter/bin/flutter build web --no-web-resources-cdn --release
```

The release output is:

```text
build/web/
```

Serve the contents of `build/web/` from the Go workbench server at the site root, while preserving the existing Go routes for `/setup`, `/api/login`, `/api/keys`, `/api/keys?id=...`, `/mcp`, and `/healthz`. The Flutter client resolves API paths against its own origin.

## API contract used by this frontend

- `GET /setup` returns 200 only while first run setup is open.
- `POST /setup` accepts form fields `email` and `password`.
- `POST /api/login` accepts JSON with `email` and `password`, then returns a session token and user profile.
- `GET /api/keys` uses the session token as a bearer token.
- `POST /api/keys` accepts JSON with `name` and returns the key record plus plaintext once.
- `DELETE /api/keys?id=<key id>` revokes one of the signed in user's keys.

## Browser pre-scan (T-I.15)

The Pre-scan tab runs the rule engine entirely in the browser
before anything is submitted: `web/engine_host.js` instantiates
the same `critic_engine.wasm` the server hosts in wazero, through
the spec 2.5 ABI, and the tab evaluates pasted or picked files
against the module's seed pack (or a pasted rules bundle). No
second engine implementation exists; the file only moves bytes
in and out of the module.

The wasm is not committed under `web/`. After building the app,
stage it into the build output:

```bash
~/toolchain/flutter/bin/flutter build web --no-web-resources-cdn --release
cd .. && scripts/stage-engine-web.sh
```

Without the staging step the tab still loads, and its first scan
reports plainly that the engine wasm was not served.
