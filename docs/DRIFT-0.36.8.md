# DRIFT 0.36.8: the releases feed moves to David's server

David settled the feed question on 2026-12-22: his own
server, whatever is best for the phone (the settled entry
is in docs/HARNESS-PLAN.md). This release is the switch
and nothing else: no feature changes.

## The new door

- URLs: https://pulse.itak.live/feed/version.json and
  https://pulse.itak.live/feed/phone-agent.apk, a sibling
  path route on the existing collector hostname, so no
  new DNS was needed.
- Hosted as a small static container named alpha83-feed
  (nginx:alpine), defined in /home/server/alpha83-feed/
  on ubuntu-server (docker-compose.yml and nginx.conf),
  files bind mounted read only from
  /home/server/alpha83-feed/files/. The Traefik router is
  Docker labels in the same shape as phone-pulse:
  Host(pulse.itak.live) with PathPrefix(/feed), priority
  100, websecure entrypoint, letsencrypt resolver; the
  plain HTTP router redirects to HTTPS through the
  existing redirect-to-https middleware.
- The layout mirrors the old feed repo: version.json
  plus the APK beside it. Range requests answer 206,
  the APK serves as application/vnd.android.package-archive,
  and the collector route on the same host is untouched
  (its container was never restarted).

## The app change

- core/01-config: the feed_url default is now
  https://pulse.itak.live/feed/version.json, and the
  updater_defaults_match_java test pins the new string.
- The migration is the load-bearing half. Settings::save
  writes the full settings set, so every installed phone
  carries the OLD GitHub address explicitly in its
  settings.json; a changed compiled default alone would
  never reach them. store.rs gains PRE_0_36_8_FEED_URL
  beside the identity-core constants, in the 0.29.0
  shape: a loaded feed_url equal to the old default is
  replaced with the current default on load, and any
  other value is left alone. Two new store tests pin
  both halves (old default upgrades, custom value
  respected); the config crate runs 57 tests.
- app-core/src/update_info.rs: the module doc now names
  the server door as the feed's home. No code changed.

## Release plumbing

release.sh publishes to the server door now, and the
GitHub flow is removed from it. The standing flow:
build, write version.json with the door's apkUrl, scp
the APK to the door's files directory first and
version.json last (so no client reads a version.json
pointing at a half written APK), chmod 644 both files
on the server (uploads land mode 660 and nginx answers
403 without this step), then read both files back over
HTTPS and verify: version.json's versionCode, bytes,
and sha256 against the local build, and a full APK
download compared by byte count and sha256. Any
mismatch fails the script before it calls the release
published. Uploads over the tunnel run about 2 to 3
minutes for the APK.

## The publish record

0.36.8 (versionCode 52, 104,060,906 bytes, sha256
aaf9c3adeac6e9438023a909f18c18e5af011f51d3a14571cd2f8dc94b836bf9)
shipped from BOTH doors:

- Server door: published by the new release.sh, which
  exited clean only after its read-back verification
  passed.
- GitHub feed: published once by hand in the old shape
  (the APK and a version.json whose apkUrl points at
  raw.githubusercontent.com), releases commit bd253a9,
  pushed and verified against ls-remote, so phones
  still polling GitHub receive the switch.
- Both doors were live-checked afterward: each serves
  versionCode 52 with its own apkUrl.

After 0.36.8, releases publish to the server door and
the GitHub feed stays frozen at 0.36.8 as the bridge.

The APK is still under the old 104,857,600 byte feed
limit (796,694 bytes of headroom). The server door
removes the reason for that limit, but the limit stays
until a later release raises it on purpose; nothing in
this release changes it.

## Proof (emulator, captures 270 to 279)

- Drive 1, the bridge crossing: a fresh 0.36.7 install
  (dumpsys versionCode 51) launched, and its first
  update check against the GitHub feed offered 0.36.8
  with the feed-move notes (capture 271). After the
  emulator's unknown-apps permission was allowed, the
  re-check downloaded and the system installer ran
  (273); dumpsys then read versionCode 52.
- Drive 2, first check on the new door: the updated
  install relaunched and was checked again from the
  Settings Updates row; no offer, as expected with both
  doors at 52 (276). The feed container's access log
  shows that install fetching /feed/version.json from
  the server door at the relaunch and again three
  seconds after the Settings row tap, with the app's
  ureq user agent; the excerpt is saved beside the
  captures as 276-drive2-feed-access-log.txt. The
  migration fired on the real install path, proven
  server-side.
- Drive 3, living on the new door: a staged test build
  (versionCode 53, versionName 0.36.9) was published to
  the server door only. The app offered it (277),
  downloaded it (the feed log records the full APK
  fetch), and installed it (278); dumpsys read
  versionCode 53. The build exists nowhere on GitHub,
  so the offer itself proves where the app now polls.
- Restore: the door was put back to 0.36.8 (APK first,
  version.json last, chmod 644) and verified from this
  VM: version.json reads versionCode 52 and the APK
  sha256 matches aaf9c3ad... above. The emulator stays
  on the test build, as expected for a proof rig.

## Gates

- 1099 workspace tests green (1097 at 0.36.7 plus the
  two new store tests); the config crate alone runs 57.
- cargo fmt --check clean. Clippy clean apart from the
  pre-existing per-crate manifest lint notes and the
  one pre-existing pa-pals suggestion, both untouched
  by this release.
- Readelf sweep clean: six libraries, every NEEDED a
  sibling or libc, libm, libdl.
- Signer SHA-256 begins 175b1863, unchanged.
- No-secret grep clean; no em dashes in new prose.

## Honest gaps

- The Settings Updates row subtitle still reads "Check
  GitHub Releases for a newer build" (visible in
  captures 276 to 278). The check goes to the server;
  only the words are stale. This release was kept to
  the door and its plumbing, so the label fix belongs
  to a later build and is recorded here rather than
  silently ridden along.
- The DRIFT-0.36.5 sighting recurred twice: after each
  update install, the relaunch returned to the Welcome
  screen instead of the settled home (capture 274 is
  one instance). Still uninvestigated; it is an
  emulator sighting, not a phone report.
- Drive 1's first install was blocked by the
  emulator's unknown-apps permission, and the
  downloaded update did not resume on its own after
  the permission was granted; a fresh check from the
  Settings row completed the update. The updater
  behaved correctly throughout; the note matters for
  any install whose permission was revoked.
- David's phone is the closing proof, as with every
  release: his 0.36.7 install should offer 0.36.8 from
  GitHub, and after it, his checks should land on the
  server door.
