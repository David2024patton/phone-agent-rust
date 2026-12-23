# Signing

- Keystore: app-android/alphaaide.keystore (in this repo)
- Alias: alphaaide
- Store and key password: not stored in this repo. The value
  lives outside the repo checkout in
  ~/workspace/phone-agent-rust/keystore-password.txt
  (permissions 600, the password as its only line). It was moved
  out of this repo on 2026-12-22 at David's order; the value
  itself was not changed (no rotation).
- How the scripts read it: app-android/build.sh reads the
  password from that file into a shell variable and passes that
  variable to keytool and apksigner. app-android/release.sh
  checks the same file before it runs build.sh, so a release
  stops early instead of failing partway through publishing.
  Set the environment variable ALPHA83_KEYSTORE_PASSWORD_FILE
  to point both scripts at a different password file; when it
  is unset they use the default file above. If the file is
  missing or empty, both scripts stop with a plain message
  naming the file. There is no fallback password in any script.
- RSA 4096, self-signed, CN=AlphaAide, created 2026-12-20.
- Cert SHA-256: 17:5B:18:63:42:95:5D:25:F3:C7:CA:77:06:6E:EC:91:1A:B4:BC:26:0A:2B:5B:84:38:F8:BD:45:EC:85:CB:7D
- This is the permanent AlphaAide key (David's call, 2026-12-20).
  Every build from 0.7.1 on is signed with it. Never regenerate
  or replace it: Android refuses updates signed with a different
  key, and the only road then is uninstall and reinstall.
- Retired: app-android/phoneagent.keystore (alias phoneagent,
  password android, CN=Phone Agent) signed everything up to
  0.7.0. Moving from an old-key build to an AlphaAide-key build
  costs one uninstall and reinstall, once.
- Build outputs (phone-agent.apk, .idsig, build/) are not
  committed; the APK is published by release.sh and rebuilt by
  build.sh.
