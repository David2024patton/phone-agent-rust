---
name: app-settings
description: Guides work inside the Android Settings app: checking and changing Wi-Fi, Bluetooth, brightness, sound, battery, display, and app settings, and verifying each change on screen. Use when the user asks to change a device setting or check how the phone is set up.
when: The owner asks to change a device setting or check how the phone is set up
apps: com.android.settings
tools: current_app, screen_summary, screen_capture, tap, scroll, swipe, type_text, launch_app, system_button
keywords: settings, wifi, bluetooth, brightness, volume
metadata:
  requires:
    bins: []
    env: []
---
Open with `launch_app` on com.android.settings, then read `screen_summary` to see the top level list.
The home screen shows rows like Network and internet, Connected devices, Apps, Battery, Display, and Sound.
Tap the row that matches the job, then read the screen again before touching anything else.
Most settings are switches: read the switch state in the summary before tapping, so you do not flip one the wrong way.
Use `scroll` to find rows below the fold instead of guessing they are missing.
For Wi-Fi and Bluetooth, the detail screen lists networks or devices; joining a new network may ask for a password only the owner knows.
Change one setting at a time, then verify: read `screen_summary` again and confirm the value or switch now shows what was asked.
Use `screen_capture` when the summary is too thin to prove the change landed.
Never turn off security settings like screen lock or Find My Device.
Never factory reset, erase, or remove an account from this app.
If a screen asks for the PIN or password, stop and hand it back to the owner.
Back out with `system_button` when the job is done and say plainly what was changed.
