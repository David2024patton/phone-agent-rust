# Signing

- Keystore: app-android/phoneagent.keystore (in this repo)
- Alias: phoneagent
- Store and key password: android
- Self-signed, CN=Phone Agent, created 2026-12-15 for the phase 1
  quick build. Rebuilds must reuse this keystore or Android will
  refuse to update an installed copy.
- Build outputs (phone-agent.apk, .idsig, build/) are not committed;
  the APK is delivered to David directly and rebuilt by build.sh.
