# Signing

- Keystore: app-android/alphaaide.keystore (in this repo)
- Alias: alphaaide
- Store and key password: 0f4e5940f450f88bd9915e3ac7c2200b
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
